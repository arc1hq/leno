//! Stretches of time or length on tracks that people add, move and resize: the
//! events of a calendar, the tasks of a plan, the clips of a video. Keep a
//! [`Spans`] in the view and the data in the app. [`Spans::layout`] gives the
//! parts of one render.
//!
//! [`leno::behavior::spans::board`] describes the keys and the sheets.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AccessibleAction, App, Bounds, CursorStyle, DispatchPhase, Div, EntityId, FocusHandle, Hitbox,
    HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Point, Role, SharedString,
    Stateful, Window, canvas, div, prelude::*, px, relative,
};
pub use leno::behavior::spans::{
    Action, Axis, Change, Options as Scale, Piece, Span,
    board::{NEW, Notice, Sheet},
    stack_spans,
};
use leno::{
    Rect,
    behavior::{
        auto_scroll::{AutoScroll, reveal},
        roving::Arrow,
        spans::board::{Board, Effect, Key},
    },
};

use crate::{
    announcer::Announcer,
    drag::{self, Pointer},
    held::{is_held, released},
    scroll_area::{Orientation, ScrollArea},
};

/// The space kept around a span that scrolls into view, in pixels.
const MARGIN: f32 = 12.;

/// Names a span and says where it is.
pub type Label = Rc<dyn Fn(&Span) -> SharedString>;
/// Takes a change into the app's data, or says why it does not.
pub type Handler = Rc<dyn Fn(&Change, &mut Window, &mut App) -> Result<(), SharedString>>;
/// Opens the span with this ID.
pub type Open = Rc<dyn Fn(&str, &mut Window, &mut App)>;
/// Words a notice. The text is the label of its span.
pub type Words = Rc<dyn Fn(&Notice, &str) -> SharedString>;

/// The board for one render.
pub struct Options {
    pub name: SharedString,
    /// What one span is, such as "event" or "clip". A screen reader says it.
    pub item: SharedString,
    /// A screen reader reads this after the name, such as what the keys do.
    pub hint: SharedString,
    pub sheets: Vec<Sheet>,
    pub spans: Vec<Span>,
    pub disabled: bool,
    pub label: Label,
    /// Replaces the English announcements.
    pub words: Option<Words>,
    /// Without this, people can only look at the spans and open them.
    pub change: Option<Handler>,
    pub open: Option<Open>,
}

/// Where one sheet was in the last frame.
#[derive(Clone, Copy)]
struct Place {
    bounds: Bounds<Pixels>,
    /// How far the area was scrolled then.
    offset: Point<Pixels>,
    /// The part of the window that it can show in.
    clip: Bounds<Pixels>,
}

struct State {
    focus: FocusHandle,
    focused: Cell<bool>,
    board: RefCell<Board>,
    area: ScrollArea,
    places: RefCell<Vec<Option<Place>>>,
    /// What to scroll to once the sheets have a size.
    wanted: Cell<Option<(usize, Rect)>>,
    opened: Cell<bool>,
    /// Effects from outside a render, which has the words for them.
    queued: RefCell<Vec<Effect>>,
    said: Announcer,
    pull: RefCell<AutoScroll<()>>,
    pointer: Cell<Option<Point<Pixels>>>,
}

/// A clonable handle to what people do with the spans, and to the scrolling.
#[derive(Clone)]
pub struct Spans(Rc<State>);

impl Spans {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            focused: Cell::default(),
            board: RefCell::default(),
            area: ScrollArea::new("spans", cx),
            places: RefCell::default(),
            wanted: Cell::default(),
            opened: Cell::default(),
            queued: RefCell::default(),
            said: Announcer::default(),
            pull: RefCell::default(),
            pointer: Cell::default(),
        }))
    }

    /// The span that the next key acts on, which is [`NEW`] while the keyboard
    /// places a new one.
    pub fn active(&self) -> Option<SharedString> {
        let board = self.0.board.borrow();
        board.active().map(|id| id.to_owned().into())
    }

    /// Choose the span that the next key acts on and scroll to it. Request a new
    /// frame after it.
    pub fn show(&self, id: &str) {
        let mut board = self.0.board.borrow_mut();
        board.set_active(Some(id.to_owned()));
        self.0.queued.borrow_mut().extend(board.enter(None));
    }

    /// Hold a new span that the keyboard can place, such as from a button. It
    /// starts at this place on a track, or after the active span.
    pub fn add(&self, at: Option<(String, f64)>, window: &mut Window, cx: &mut App) {
        let effects = self.0.board.borrow_mut().place(at);
        self.0.queued.borrow_mut().extend(effects);
        self.0.focus.focus(window, cx);
        window.refresh();
    }

    /// The scrolling around the sheets, for drawing bars over them.
    pub fn area(&self) -> &ScrollArea {
        &self.0.area
    }

    /// Whether the board has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Match the board to the app's spans. Bind and draw what this returns.
    pub fn layout(&self, mut options: Options, window: &mut Window, cx: &mut App) -> Parts {
        let state = &self.0;
        let fixed = options.disabled || options.change.is_none();
        for sheet in &mut options.sheets {
            sheet.draws &= !fixed;
        }
        for span in &mut options.spans {
            span.disabled |= fixed;
        }
        let own = state.focus.is_focused(window);
        if options.disabled && own {
            window.blur(cx);
        }
        let left = {
            let mut board = state.board.borrow_mut();
            board.sync(&options.sheets, &options.spans);
            let pressed = board.pressed().is_some();
            if (options.disabled && pressed) || (board.is_carrying() && !own) {
                board.cancel()
            } else {
                Vec::new()
            }
        };
        state.places.borrow_mut().resize(options.sheets.len(), None);
        let parts = Parts(Rc::new(Bound {
            spans: self.clone(),
            options,
            page: window.current_view(),
        }));
        let bound = &parts.0;
        bound.show(left);
        let visible = self.is_focus_visible(window);
        if state.focused.replace(visible) != visible && visible {
            let entered = state.board.borrow_mut().enter(bound.seen());
            bound.show(entered);
        }
        bound.show(state.queued.take());
        bound.pull(window);
        bound.settle();
        parts
    }
}

impl gpui::Focusable for Spans {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}

struct Bound {
    spans: Spans,
    options: Options,
    page: EntityId,
}

/// The parts of one render, to bind to elements. A clone is cheap.
#[derive(Clone)]
pub struct Parts(Rc<Bound>);

impl Parts {
    /// Bind the element around all sheets, which takes the focus. Give it an ID.
    pub fn root(&self, element: Stateful<Div>) -> Stateful<Div> {
        let (state, options) = (&self.0.spans.0, &self.0.options);
        let element = element.role(Role::ListBox).aria_label(options.name.clone());
        if options.disabled {
            return element.aria_description("Disabled");
        }
        let (keys, drag) = (self.clone(), self.clone());
        released(element)
            .when(!options.hint.is_empty(), |el| {
                el.aria_description(options.hint.clone())
            })
            .track_focus(&state.focus)
            .on_key_down(move |event, window, cx| {
                let bound = &keys.0;
                let own = bound.spans.0.focus.is_focused(window);
                if own && !window.default_prevented() && bound.key(event, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify(bound.page);
                }
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        drag.0.cursor(window);
                        drag.follow(window);
                    },
                )
                .absolute()
                .size_0(),
            )
            .children(state.said.node())
    }

    /// Bind the element that the spans of a sheet lie on. It must be as large as
    /// the whole sheet and have a position, such as relative. Place its pieces
    /// inside. To scroll it, put it in the view of [`Spans::area`].
    pub fn surface(&self, element: Stateful<Div>, sheet: usize) -> Stateful<Div> {
        let (place, listen) = (self.clone(), self.clone());
        let measure = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            place.0.measure(sheet, bounds, window, cx);
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            if !listen.0.options.disabled {
                listen.press(sheet, hitbox, window);
            }
        };
        element.child(canvas(measure, listen).absolute().inset_0().size_full())
    }

    /// The pieces to draw on a sheet, in reading order. One that the pointer or
    /// the keyboard holds is already where it would go.
    pub fn pieces(&self, sheet: usize) -> Vec<Piece> {
        self.0.spans.0.board.borrow().pieces(sheet)
    }

    /// Place and bind one piece. Give it an ID.
    pub fn span(&self, element: Stateful<Div>, sheet: usize, piece: &Piece) -> Stateful<Div> {
        let options = &self.0.options;
        let [x, y, w, h] = piece.rect;
        let element = element
            .absolute()
            .left(relative(x))
            .top(relative(y))
            .w(relative(w))
            .h(relative(h));
        let fixed = options.disabled || piece.span.disabled;
        let element = element.when(!fixed, |el| el.children(self.0.handles(sheet, piece)));
        // A span is one thing with one name, however many pieces it has.
        if piece.index > 0 {
            return element;
        }
        let item = options.item.clone();
        let element = element
            .role(Role::ListBoxOption)
            .aria_label((options.label)(&piece.span))
            .aria_selected(self.is_active(piece))
            .a11y_synthetic_children(move |tree| {
                if !item.is_empty() {
                    tree.parent_node().set_role_description(item.to_string());
                }
            })
            .when(options.disabled, |el| el.aria_description("Disabled"))
            .when(
                !options.disabled && options.change.is_some() && fixed,
                |el| el.aria_description("Locked"),
            )
            .when(self.is_active(piece), Stateful::aria_active_descendant);
        if options.disabled {
            return element;
        }
        let (this, id) = (self.clone(), piece.span.id.clone());
        element.on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
            let state = &this.0.spans.0;
            state.board.borrow_mut().set_active(Some(id.clone()));
            this.0.apply(vec![Effect::Open(id.clone())], window, cx);
            cx.notify(this.0.page);
        })
    }

    /// Whether the next key acts on this span.
    pub fn is_active(&self, piece: &Piece) -> bool {
        self.0.spans.0.board.borrow().active() == Some(&piece.span.id)
    }

    /// What the pointer or the keyboard is doing to this span. A press that has
    /// not moved yet does nothing.
    pub fn action(&self, piece: &Piece) -> Option<Action> {
        let board = self.0.spans.0.board.borrow();
        let busy = board.is_carrying() || board.is_dragging();
        board.action(&piece.span.id).filter(|_| busy)
    }

    /// Start with a press on the sheet.
    fn press(&self, sheet: usize, hitbox: Hitbox, window: &mut Window) {
        let (this, over) = (self.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && !window.default_prevented()
                && over.is_hovered(window)
            {
                this.0.press(sheet, event.position, window, cx);
            }
        });
        // A finger scrolls, unless it rests first.
        let this = self.clone();
        drag::rest(hitbox, window, move |at, window, cx| {
            this.0.press(sheet, at, window, cx);
        });
    }

    /// Follow a drag anywhere, including outside the window.
    fn follow(&self, window: &mut Window) {
        let this = self.clone();
        drag::follow(window, move |pointer, window, cx| {
            let bound = &this.0;
            if !bound.is_pressed() {
                return;
            }
            match pointer {
                Pointer::Move(at) => bound.drag(at, cx),
                Pointer::Up(at) => {
                    // The last move may not have been reported.
                    bound.move_to(at);
                    bound.release(window, cx);
                }
                Pointer::Lost => bound.release(window, cx),
                Pointer::Cancel => bound.cancel(cx),
            }
        });
    }
}

impl Bound {
    fn state(&self) -> &State {
        &self.spans.0
    }

    fn is_pressed(&self) -> bool {
        self.state().board.borrow().pressed().is_some()
    }

    fn measure(&self, sheet: usize, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
        let state = self.state();
        let place = Place {
            bounds,
            offset: state.area.handle().offset(),
            clip: window.content_mask().bounds,
        };
        let size = [bounds.size.width.as_f32(), bounds.size.height.as_f32()];
        state.board.borrow_mut().measure(sheet, size);
        if let Some(slot) = state.places.borrow_mut().get_mut(sheet) {
            *slot = Some(place);
        }
        // Scrolling to a place had to wait for these sizes.
        if !state.opened.get() || state.wanted.get().is_some() {
            let page = self.page;
            window.defer(cx, move |_, cx| cx.notify(page));
        }
    }

    /// Where a sheet is now that the area may have scrolled.
    fn place(&self, sheet: usize) -> Option<Place> {
        let mut place = self.state().places.borrow().get(sheet).copied().flatten()?;
        let offset = self.state().area.handle().offset();
        let moved = offset - place.offset;
        if self.scrolls(place, Orientation::Horizontal) {
            place.bounds.origin.x += moved.x;
        }
        if self.scrolls(place, Orientation::Vertical) {
            place.bounds.origin.y += moved.y;
        }
        place.offset = offset;
        Some(place)
    }

    /// Whether a sheet moves with the scrolling area along an axis. One that
    /// shows outside the view, such as a row above it, does not.
    fn scrolls(&self, place: Place, orientation: Orientation) -> bool {
        let view = self.state().area.handle().bounds();
        let (from, to) = (along(view.origin, orientation), end(view, orientation));
        along(place.clip.origin, orientation) >= from - 0.5
            && end(place.clip, orientation) <= to + 0.5
    }

    /// The part of the first scrolling sheet that is on screen.
    fn seen(&self) -> Option<(usize, Rect)> {
        (0..self.options.sheets.len()).find_map(|sheet| {
            let place = self.place(sheet)?;
            if !self.scrolls(place, Orientation::Vertical) {
                return None;
            }
            let (all, part) = (place.bounds, place.bounds.intersect(&place.clip));
            let (w, h) = (all.size.width.as_f32(), all.size.height.as_f32());
            let from = part.origin - all.origin;
            Some((
                sheet,
                [
                    from.x.as_f32() / w,
                    from.y.as_f32() / h,
                    part.size.width.as_f32() / w,
                    part.size.height.as_f32() / h,
                ],
            ))
        })
    }

    /// Carry out effects that ask nothing of the app.
    fn show(&self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Say(notice, span) => self.say(&notice, &span),
                Effect::Reveal(sheet, rect) => self.state().wanted.set(Some((sheet, rect))),
                Effect::Ask(_) | Effect::Open(_) => {}
            }
        }
    }

    fn say(&self, notice: &Notice, span: &Span) {
        let label = (self.options.label)(span);
        let words = match &self.options.words {
            Some(words) => words(notice, &label),
            None => notice.message(&label).into(),
        };
        self.state().said.put(words);
    }

    fn apply(&self, effects: Vec<Effect>, window: &mut Window, cx: &mut App) {
        for effect in effects {
            match effect {
                Effect::Ask(change) => {
                    let answer = match &self.options.change {
                        Some(handler) => handler(&change, window, cx),
                        None => Err(SharedString::default()),
                    };
                    let answer = answer.map_err(|reason| reason.to_string());
                    let after = self.state().board.borrow_mut().settle(answer);
                    self.show(after);
                }
                Effect::Open(id) => {
                    if let Some(open) = &self.options.open {
                        open(&id, window, cx);
                    }
                }
                Effect::Say(..) | Effect::Reveal(..) => self.show(vec![effect]),
            }
        }
    }

    fn local(&self, sheet: usize, at: Point<Pixels>) -> Option<leno::Point> {
        let at = at - self.place(sheet)?.bounds.origin;
        Some(drag::pair(at))
    }

    fn press(&self, sheet: usize, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(local) = self.local(sheet, at) else {
            return;
        };
        let state = self.state();
        state.focus.focus(window, cx);
        let effects = state.board.borrow_mut().press(sheet, local);
        self.show(effects);
        window.prevent_default();
        cx.stop_propagation();
        cx.notify(self.page);
    }

    fn drag(&self, at: Point<Pixels>, cx: &mut App) {
        self.state().pointer.set(Some(at));
        self.move_to(at);
        cx.notify(self.page);
    }

    fn move_to(&self, at: Point<Pixels>) {
        let mut board = self.state().board.borrow_mut();
        let local = board.pressed().and_then(|sheet| self.local(sheet, at));
        let Some(local) = local else {
            return;
        };
        board.drag(local);
        if board.is_dragging()
            && let Some((sheet, local)) = self.under(at)
        {
            board.drag_over(sheet, local);
        }
    }

    /// The sheet that shows at a point, and where on it that is.
    fn under(&self, at: Point<Pixels>) -> Option<(usize, leno::Point)> {
        (0..self.options.sheets.len()).find_map(|sheet| {
            let place = self.place(sheet)?;
            let shown = place.bounds.intersect(&place.clip);
            let local = self.local(sheet, at)?;
            shown.contains(&at).then_some((sheet, local))
        })
    }

    fn still(&self) {
        self.state().pointer.set(None);
        self.state().pull.borrow_mut().stop();
    }

    fn release(&self, window: &mut Window, cx: &mut App) {
        self.still();
        let effects = self.state().board.borrow_mut().release();
        self.apply(effects, window, cx);
        cx.notify(self.page);
    }

    fn cancel(&self, cx: &mut App) {
        self.still();
        let effects = self.state().board.borrow_mut().cancel();
        self.show(effects);
        cx.notify(self.page);
    }

    /// Scroll while a drag is held near an edge.
    fn pull(&self, window: &Window) {
        let state = self.state();
        let Some(at) = state.pointer.get() else {
            return;
        };
        if !self.is_pressed() {
            self.still();
            return;
        }
        // The wheel may have moved the sheet under the pointer.
        self.move_to(at);
        let sheet = state.board.borrow().over();
        let Some(place) = sheet.and_then(|sheet| self.place(sheet)) else {
            return;
        };
        if !state.board.borrow().is_dragging() {
            return;
        }
        let mut view = drag::scroller((), None, &state.area);
        for (limit, orientation) in view
            .limit
            .iter_mut()
            .zip([Orientation::Horizontal, Orientation::Vertical])
        {
            if !self.scrolls(place, orientation) {
                *limit = 0.;
            }
        }
        // A pointer beside the view still pulls it.
        let [left, top, width, height] = view.bounds;
        let [x, y] = drag::pair(at);
        let mut pull = state.pull.borrow_mut();
        pull.update([
            x.clamp(left, left + width.max(0.)),
            y.clamp(top, top + height.max(0.)),
        ]);
        let steps = pull.tick(Some(&()), &[view]);
        let Some(step) = steps.first() else {
            return;
        };
        drag::scroll(&state.area, step.by);
        self.move_to(at);
        window.request_animation_frame();
    }

    /// Scroll to what the keyboard or the app wants to see.
    fn settle(&self) {
        let state = self.state();
        if !state.opened.get() {
            let opening = state.board.borrow().opening();
            let sheet = opening.map_or(0, |(sheet, _)| sheet);
            let Some((place, sheet)) = self.place(sheet).zip(self.options.sheets.get(sheet)) else {
                return;
            };
            state.opened.set(true);
            let scale = sheet.options;
            if scale.rtl && self.scrolls(place, Orientation::Horizontal) {
                let reach = state.area.bar(Orientation::Horizontal).reach();
                state.area.set_offset(Orientation::Horizontal, reach);
            }
            if let Some((_, rect)) = opening {
                self.reveal(place, rect, Some(scale));
            }
        }
        if let Some((sheet, rect)) = state.wanted.get()
            && let Some(place) = self.place(sheet)
        {
            state.wanted.set(None);
            self.reveal(place, rect, None);
        }
    }

    /// Scroll a part of a sheet into view. `lead` puts it where its axis starts.
    fn reveal(&self, place: Place, [x, y, w, h]: Rect, lead: Option<Scale>) {
        let area = &self.state().area;
        let view = area.handle().bounds();
        for (orientation, from, length) in [
            (Orientation::Horizontal, x, w),
            (Orientation::Vertical, y, h),
        ] {
            if !self.scrolls(place, orientation) {
                continue;
            }
            let axis = match orientation {
                Orientation::Horizontal => Axis::Horizontal,
                Orientation::Vertical => Axis::Vertical,
            };
            let whole = end(place.bounds, orientation) - along(place.bounds.origin, orientation);
            let offset = area.offset(orientation);
            let start = along(place.bounds.origin - view.origin, orientation) + offset;
            let from = start + from * whole - MARGIN;
            let to = from + length * whole + MARGIN * 2.;
            let room = end(view, orientation) - along(view.origin, orientation);
            let offset = match lead.filter(|scale| scale.axis == axis) {
                Some(scale) if scale.rtl && axis == Axis::Horizontal => to - room,
                Some(_) => from,
                None => reveal(offset, room, [from, to]),
            };
            let reach = area.bar(orientation).reach();
            area.set_offset(orientation, offset.clamp(0., reach));
        }
    }

    /// Strips over the ends of a span that show it can be resized there.
    fn handles(&self, sheet: usize, piece: &Piece) -> Vec<Div> {
        let Some(sheet) = self.options.sheets.get(sheet) else {
            return Vec::new();
        };
        let (reach, flip) = (px(sheet.reach), sheet.options.rtl);
        let strip = |first: bool| match sheet.options.axis {
            Axis::Vertical => div()
                .absolute()
                .left_0()
                .w_full()
                .h(reach)
                .max_h(relative(0.25))
                .cursor(CursorStyle::ResizeUpDown)
                .map(|el| if first { el.top_0() } else { el.bottom_0() }),
            Axis::Horizontal => div()
                .absolute()
                .top_0()
                .h_full()
                .w(reach)
                .max_w(relative(0.25))
                .cursor(CursorStyle::ResizeLeftRight)
                .map(|el| {
                    if first == flip {
                        el.right_0()
                    } else {
                        el.left_0()
                    }
                }),
        };
        let start = piece.starts.then(|| strip(true));
        start
            .into_iter()
            .chain(piece.ends.then(|| strip(false)))
            .collect()
    }

    /// Keep the cursor of a drag wherever the pointer goes.
    fn cursor(&self, window: &mut Window) {
        let board = self.state().board.borrow();
        if !board.is_dragging() {
            return;
        }
        let Some(at) = board.over() else {
            return;
        };
        let mut pieces = board.pieces(at).into_iter();
        let action = pieces.find_map(|piece| board.action(&piece.span.id));
        let (Some(sheet), Some(action)) = (self.options.sheets.get(at), action) else {
            return;
        };
        window.set_window_cursor_style(match (action, sheet.options.axis) {
            (Action::Move | Action::Delete, _) => CursorStyle::ClosedHand,
            (Action::Draw | Action::Resize, Axis::Vertical) => CursorStyle::ResizeUpDown,
            (Action::Draw | Action::Resize, Axis::Horizontal) => CursorStyle::ResizeLeftRight,
        });
    }

    /// Returns whether the key did something here.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        if mods.alt || mods.function || mods.control || mods.platform {
            return false;
        }
        let shift = mods.shift;
        let arrow = |arrow| Key::Arrow { arrow, shift };
        let key = match stroke.key.as_str() {
            "up" => arrow(Arrow::Up),
            "down" => arrow(Arrow::Down),
            "left" => arrow(Arrow::Left),
            "right" => arrow(Arrow::Right),
            _ if shift => return false,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => return self.page(-1., window),
            "pagedown" => return self.page(1., window),
            "enter" => Key::Enter,
            "space" => Key::Space,
            "escape" => Key::Escape,
            "delete" | "backspace" => Key::Delete,
            "n" => Key::New,
            _ => return false,
        };
        // One press picks up, and a repeat of it must not drop again.
        let once = !matches!(key, Key::Arrow { .. } | Key::Home | Key::End);
        if once && is_held(event, cx) {
            return key != Key::Escape;
        }
        let effects = self.state().board.borrow_mut().key(key);
        let Some(effects) = effects else {
            return false;
        };
        if key == Key::Escape {
            self.still();
        }
        self.apply(effects, window, cx);
        true
    }

    /// Scroll by a screen and keep a strip of the last one.
    fn page(&self, by: f32, window: &mut Window) -> bool {
        let area = &self.state().area;
        let side = Orientation::Vertical;
        let view = area.handle().bounds().size.height.as_f32();
        let from = area.offset(side);
        let to = (from + by * view * crate::scroll_area::PAGE).clamp(0., area.bar(side).reach());
        let moves = (to - from).abs() > f32::EPSILON;
        if moves {
            area.set_offset(side, to);
            window.refresh();
        }
        moves
    }
}

fn along(at: Point<Pixels>, orientation: Orientation) -> f32 {
    match orientation {
        Orientation::Horizontal => at.x.as_f32(),
        Orientation::Vertical => at.y.as_f32(),
    }
}

fn end(bounds: Bounds<Pixels>, orientation: Orientation) -> f32 {
    along(bounds.bottom_right(), orientation)
}
