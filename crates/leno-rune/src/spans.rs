//! Stretches of time or length on tracks that people add, move and resize: the
//! events of a calendar, the tasks of a plan, the clips of a video. Keep a
//! [`Model`] in app state beside the data. [`Spans::layout`] gives the parts of
//! one view.
//!
//! [`leno::behavior::spans::board`] describes the keys and the sheets. Places
//! count from where a line starts, so leave `rtl` off: Rune turns them around.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

pub use leno::behavior::auto_scroll::Inset;
use leno::behavior::auto_scroll::{Scroller, reveal};
use leno::behavior::roving::Arrow;
use leno::behavior::spans::board::{Board, Effect, Key as BoardKey};
pub use leno::behavior::spans::{
    Action, Axis, Change, Options as Scale, Piece, Span,
    board::{NEW, Notice, Sheet},
    stack_spans,
};
use leno::{Point, Rect};
use rune::{
    Cursor, Direction, Drag, El, Key, KeyEvent, LiveRegion, Phase, PointerKind, Spring, Transition,
    Tx, a11y, el,
};

use crate::drag::Pull;
use crate::listbox::{modifiers, selected};
use crate::scroll_area::{self, ScrollArea, Side};

/// The space kept around a span that scrolls into view, in pixels.
const MARGIN: f32 = 12.0;
/// A finger that moved less than this has tapped.
const TAP: f32 = 8.0;
/// The part of the view that a page key scrolls.
const PAGE: f32 = leno::pattern::scroll_area::PAGE;

/// Names a span and says where it is.
pub type Label = Rc<dyn Fn(&Span) -> String>;
/// Takes a change into the app's data, or says why it does not.
pub type Handler<S> = Rc<dyn Fn(&mut S, &Change, &mut Tx) -> Result<(), String>>;
/// Opens the span with this ID.
pub type Open<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;
/// Words a notice. The text is the label of its span.
pub type Words = Rc<dyn Fn(&Notice, &str) -> String>;
type Get<S> = Rc<dyn Fn(&mut S) -> &mut Model>;

/// What the last view showed, for events that reach the model before the next.
#[derive(Clone)]
struct Latest {
    id: String,
    sheets: Vec<Sheet>,
    spans: Vec<Span>,
    inset: Inset,
    disabled: bool,
    label: Label,
    words: Option<Words>,
}

#[derive(Default)]
struct Shared {
    latest: RefCell<Option<Latest>>,
    /// Each sheet in the window, as the layout places it.
    places: RefCell<Vec<Option<Rect>>>,
    opened: Cell<bool>,
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared").finish_non_exhaustive()
    }
}

/// What people do with the spans, and the scrolling. Clones scroll together.
#[derive(Clone, Debug)]
pub struct Model {
    board: Board,
    area: ScrollArea,
    pull: Pull,
    shared: Rc<Shared>,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

/// The key of the element that scrolls.
pub fn view_key(id: &str) -> String {
    format!("{id}-view")
}

/// The key of one piece of a span.
pub fn piece_key(id: &str, span: &str, piece: usize) -> String {
    let span = if span == NEW { "new" } else { span };
    format!("{id}-span-{span}-{piece}")
}

impl Model {
    pub fn new() -> Self {
        Self {
            board: Board::default(),
            area: ScrollArea::new(),
            pull: Pull::default(),
            shared: Rc::default(),
        }
    }

    /// The span that the next key acts on, which is [`NEW`] while the keyboard
    /// places a new one.
    pub fn active(&self) -> Option<String> {
        // The app may have changed its spans since the last event.
        let mut now = self.clone();
        now.sync();
        now.board.active().map(str::to_owned)
    }

    /// Choose the span that the next key acts on and scroll to it.
    pub fn show(&mut self, id: &str, tx: &mut Tx) {
        self.sync();
        self.board.set_active(Some(id.to_owned()));
        let effects = self.board.enter(None);
        self.carry_out(effects, tx);
    }

    /// Hold a new span that the keyboard can place, such as from a button. It
    /// starts at this place on a track, or after the active span.
    pub fn add(&mut self, at: Option<(String, f64)>, tx: &mut Tx) {
        self.sync();
        let effects = self.board.place(at);
        self.carry_out(effects, tx);
        if let Some(latest) = &*self.shared.latest.borrow() {
            tx.focus(latest.id.clone(), true);
        }
    }

    /// The scrolling around the sheets, for drawing bars over them.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// Match the board to the last view.
    fn sync(&mut self) {
        let latest = self.shared.latest.borrow();
        if let Some(latest) = &*latest {
            self.board.sync(&latest.sheets, &latest.spans);
            if latest.disabled {
                let _ = self.board.cancel();
            }
        }
        for (at, place) in self.shared.places.borrow().iter().enumerate() {
            if let Some([_, _, w, h]) = place {
                self.board.measure(at, [*w, *h]);
            }
        }
    }

    /// Carry out effects that ask nothing of the app.
    fn carry_out(&self, effects: Vec<Effect>, tx: &mut Tx) {
        for effect in effects {
            match effect {
                Effect::Say(notice, span) => self.say(&notice, &span, tx),
                Effect::Reveal(sheet, rect) => {
                    self.shared.reveal(&self.area, sheet, rect, None, tx);
                }
                Effect::Ask(_) | Effect::Open(_) => {}
            }
        }
    }

    fn say(&self, notice: &Notice, span: &Span, tx: &mut Tx) {
        let Some(Latest { label, words, .. }) = self.shared.latest.borrow().clone() else {
            return;
        };
        let label = label(span);
        let words = match words {
            Some(words) => words(notice, &label),
            None => notice.message(&label),
        };
        tx.announce(words, LiveRegion::Polite);
    }

    /// Move what a pointer holds. `at` is on the sheet that it pressed.
    fn drag_to(&mut self, sheet: usize, at: Point) {
        self.board.drag(at);
        if self.board.is_dragging()
            && let Some((over, at)) = self.under(sheet, at)
        {
            self.board.drag_over(over, at);
        }
    }

    /// The sheet that shows at a point of the one that was pressed.
    fn under(&self, pressed: usize, at: Point) -> Option<(usize, Point)> {
        let (from, latest) = self.shared.shown(&self.area, pressed)?;
        let at = [from[0] + at[0], from[1] + at[1]];
        let Inset {
            top,
            right,
            bottom,
            left,
        } = latest.inset;
        let (view, before, after) = (self.area.view(), [left, top], [right, bottom]);
        (0..latest.sheets.len()).find_map(|sheet| {
            let (place, _) = self.shared.place(&self.area, sheet)?;
            let (shown, _) = self.shared.shown(&self.area, sheet)?;
            let on = [0, 1].into_iter().all(|axis| {
                let fixed = pinned(place, latest.inset, axis);
                let start = if fixed { 0.0 } else { before[axis] };
                let end = view[axis] - after[axis];
                let (from, to) = (shown[axis], shown[axis] + shown[axis + 2]);
                (from.max(start)..to.min(end)).contains(&at[axis])
            });
            on.then_some((sheet, [at[0] - shown[0], at[1] - shown[1]]))
        })
    }

    /// Scroll while a drag is held near an edge. `at` is on the sheet that was
    /// pressed.
    fn follow(&mut self, pressed: usize, at: Point, tx: &mut Tx) {
        let Some((from, latest)) = self.shared.shown(&self.area, pressed) else {
            return;
        };
        let over = self.board.over().unwrap_or(pressed);
        let Some((place, _)) = self.shared.place(&self.area, over) else {
            return;
        };
        let (view, offset) = (self.area.view(), self.area.offset());
        let limit = |axis: usize| {
            if pinned(place, latest.inset, axis) {
                0.0
            } else {
                self.area.reach(SIDES[axis])
            }
        };
        let limit = [limit(0), limit(1)];
        // A pointer beside the view still pulls it.
        let on = |axis: usize| (from[axis] + at[axis]).clamp(0.0, view[axis]);
        let views = [Scroller {
            key: (),
            parent: None,
            bounds: [0.0, 0.0, view[0], view[1]],
            inset: latest.inset,
            offset,
            limit,
        }];
        let at = [on(0), on(1)];
        let steps = self.pull.tick(at, &(), &views, tx.drag_repeat(), tx);
        if let Some(((), by)) = steps.first() {
            let key = view_key(&latest.id);
            if by[0] != 0.0 {
                tx.scroll_to_x(key.clone(), offset[0] + by[0]);
            }
            if by[1] != 0.0 {
                tx.scroll_to_y(key, offset[1] + by[1]);
            }
            tx.drag_repeat_next_frame();
        }
    }
}

const SIDES: [Side; 2] = [Side::Horizontal, Side::Vertical];

/// Whether a sheet lies in the part of the view that stays put.
fn pinned(place: Rect, inset: Inset, axis: usize) -> bool {
    let room = [inset.left, inset.top][axis];
    place[axis] + place[axis + 2] <= room + 0.5
}

impl Shared {
    /// Where a sheet lies in the scrolling content, from where a line starts.
    fn place(&self, area: &ScrollArea, sheet: usize) -> Option<(Rect, Latest)> {
        let [x, y, w, h] = (*self.places.borrow().get(sheet)?)?;
        let [left, top, width, _] = area.content();
        let x = if area.rtl() {
            left + width - x - w
        } else {
            x - left
        };
        Some(([x, y - top, w, h], self.latest.borrow().clone()?))
    }

    /// Where a sheet lies in the view now.
    fn shown(&self, area: &ScrollArea, sheet: usize) -> Option<(Rect, Latest)> {
        let (mut place, latest) = self.place(area, sheet)?;
        for (axis, offset) in area.offset().into_iter().enumerate() {
            if !pinned(place, latest.inset, axis) {
                place[axis] -= offset;
            }
        }
        Some((place, latest))
    }

    /// Scroll a part of a sheet into view. `lead` puts it where its axis starts.
    fn reveal(&self, area: &ScrollArea, sheet: usize, rect: Rect, lead: Option<Axis>, tx: &mut Tx) {
        let Some((place, latest)) = self.place(area, sheet) else {
            return;
        };
        let Inset {
            top,
            right,
            bottom,
            left,
        } = latest.inset;
        for (axis, before, after) in [(0, left, right), (1, top, bottom)] {
            if pinned(place, latest.inset, axis) {
                continue;
            }
            let from = place[axis] + rect[axis] * place[axis + 2] - before - MARGIN;
            let to = from + rect[axis + 2] * place[axis + 2] + MARGIN * 2.0;
            let room = area.view()[axis] - before - after;
            let leads = lead == Some([Axis::Horizontal, Axis::Vertical][axis]);
            let offset = if leads {
                from
            } else {
                reveal(area.offset()[axis], room, [from, to])
            };
            let offset = offset.clamp(0.0, area.reach(SIDES[axis]));
            let key = view_key(&latest.id);
            if axis == 0 {
                tx.scroll_to_x(key, offset);
            } else {
                tx.scroll_to_y(key, offset);
            }
        }
    }

    /// Scroll to where the first sheet starts, once everything has a size.
    fn open(&self, area: &ScrollArea, tx: &mut Tx) {
        if self.opened.get() || area.view().contains(&0.0) {
            return;
        }
        let Some(latest) = self.latest.borrow().clone() else {
            return;
        };
        let mut board = Board::default();
        board.sync(&latest.sheets, &[]);
        let Some((sheet, rect)) = board.opening() else {
            self.opened.set(true);
            return;
        };
        if self.place(area, sheet).is_some() {
            self.opened.set(true);
            let axis = latest.sheets.get(sheet).map(|sheet| sheet.options.axis);
            self.reveal(area, sheet, rect, axis, tx);
        }
    }

    /// The part of the first scrolling sheet that is on screen.
    fn seen(&self, area: &ScrollArea) -> Option<(usize, Rect)> {
        let sheets = self.places.borrow().len();
        (0..sheets).find_map(|sheet| {
            let ([x, y, w, h], latest) = self.place(area, sheet)?;
            if pinned([x, y, w, h], latest.inset, 1) || w <= 0.0 || h <= 0.0 {
                return None;
            }
            let (view, offset, inset) = (area.view(), area.offset(), latest.inset);
            let (left, top) = (offset[0] + inset.left - x, offset[1] + inset.top - y);
            let wide = view[0] - inset.left - inset.right;
            let high = view[1] - inset.top - inset.bottom;
            Some((sheet, [left / w, top / h, wide / w, high / h]))
        })
    }
}

/// The board for one view.
pub struct Spans<S> {
    /// Unique in the window.
    pub id: String,
    pub name: String,
    /// What one span is, such as "event" or "clip". A screen reader says it.
    pub item: String,
    /// A screen reader reads this after the name, such as what the keys do.
    pub hint: String,
    pub sheets: Vec<Sheet>,
    pub spans: Vec<Span>,
    pub disabled: bool,
    /// What sticky elements cover at each edge of the view. A sheet inside it
    /// does not scroll.
    pub inset: Inset,
    pub label: Label,
    /// Replaces the English announcements.
    pub words: Option<Words>,
    /// Without this, people can only look at the spans and open them.
    pub change: Option<Handler<S>>,
    pub open: Option<Open<S>>,
}

impl<S: 'static> Spans<S> {
    /// Match the board to the app's spans. Bind and draw what this returns.
    pub fn layout(
        mut self,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + 'static,
    ) -> Parts<S> {
        let fixed = self.disabled || self.change.is_none();
        for sheet in &mut self.sheets {
            sheet.options.rtl = false;
            sheet.draws &= !fixed;
        }
        for span in &mut self.spans {
            span.disabled |= fixed;
        }
        let shared = &model.shared;
        shared.places.borrow_mut().resize(self.sheets.len(), None);
        shared.latest.replace(Some(Latest {
            id: self.id.clone(),
            sheets: self.sheets.clone(),
            spans: self.spans.clone(),
            inset: self.inset,
            disabled: self.disabled,
            label: self.label.clone(),
            words: self.words.clone(),
        }));
        let mut model = model.clone();
        model.sync();
        Parts(Rc::new(Bound {
            spans: self,
            model,
            get: Rc::new(get),
        }))
    }
}

struct Bound<S> {
    spans: Spans<S>,
    /// The model as this view shows it.
    model: Model,
    get: Get<S>,
}

/// The parts of one view, to bind to elements. A clone is cheap.
pub struct Parts<S>(Rc<Bound<S>>);

impl<S> Clone for Parts<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S: 'static> Parts<S> {
    fn id(&self) -> &str {
        &self.0.spans.id
    }

    /// Bind the element around all sheets, which takes the focus.
    pub fn root(&self, element: El) -> El {
        let (spans, model) = (&self.0.spans, &self.0.model);
        let element = model
            .area
            .area(element)
            .key(&spans.id)
            .role("listbox")
            .label(spans.name.as_str())
            .description(spans.hint.as_str())
            .focusable(true)
            .no_focus_ring();
        if spans.disabled {
            return element.disabled(true);
        }
        let element = match model.board.active() {
            Some(active) => element.active_descendant(piece_key(&spans.id, active, 0)),
            None => element,
        };
        let (keys, focus, act) = (self.clone(), self.clone(), self.clone());
        element
            .on_focus_change(move |s: &mut S, inside, tx| focus.focus(s, inside, tx))
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                tx.focused() == Some(keys.id()) && keys.key(s, event, tx)
            })
            .on_a11y_action(move |s: &mut S, key, action, tx| {
                let clicked = (action == a11y::Action::Click).then(|| act.span_of(key));
                let Some(id) = clicked.flatten() else {
                    return false;
                };
                let model = (act.0.get)(s);
                model.sync();
                model.board.set_active(Some(id.clone()));
                tx.focus(act.id().to_owned(), false);
                act.apply(s, vec![Effect::Open(id)], tx);
                true
            })
    }

    fn span_of(&self, key: &str) -> Option<String> {
        let mut spans = self.0.spans.spans.iter().map(|span| &span.id);
        let found = spans.find(|id| piece_key(self.id(), id, 0) == key);
        found.cloned()
    }

    /// The element that scrolls `content`. It needs a bounded size.
    pub fn view(&self, element: El, axis: scroll_area::Axis, content: El) -> El {
        let area = &self.0.model.area;
        area.viewport(element, &view_key(self.id()), axis, content)
            .focusable(false)
            .motion(Spring::NONE)
    }

    /// Bind the element that the spans of a sheet lie on. It must be as large as
    /// the whole sheet. Place its pieces inside.
    pub fn surface(&self, element: El, sheet: usize) -> El {
        let (shared, area) = (self.0.model.shared.clone(), self.0.model.area.clone());
        let (mouse, touch) = (self.clone(), self.clone());
        let board = &self.0.model.board;
        let element = if board.pressed() == Some(sheet) && board.is_dragging() {
            element.cursor(self.cursor(board.over().unwrap_or(sheet)))
        } else {
            element
        };
        let element = element.motion(Spring::NONE).on_layout_any(move |rect, tx| {
            tx.live_only();
            if let Some(place) = shared.places.borrow_mut().get_mut(sheet) {
                *place = Some(rect);
            }
            shared.open(&area, tx);
        });
        if self.0.spans.disabled {
            return element;
        }
        element
            .on_drag(move |s: &mut S, drag: &mut Drag, tx| {
                if drag.touch() {
                    mouse.tap(s, sheet, drag, tx);
                } else {
                    mouse.drag(s, sheet, drag, tx);
                }
            })
            // A finger scrolls, unless it rests first.
            .touch_drag_axis(true)
            .long_press_pointer_kinds([PointerKind::Touch])
            .on_long_press_drag(move |s: &mut S, drag: &mut Drag, tx| {
                touch.drag(s, sheet, drag, tx);
            })
    }

    /// The pieces to draw on a sheet, in reading order. One that the pointer or
    /// the keyboard holds is already where it would go.
    pub fn pieces(&self, sheet: usize) -> Vec<Piece> {
        self.0.model.board.pieces(sheet)
    }

    /// Place and bind one piece.
    pub fn span(&self, element: El, sheet: usize, piece: &Piece) -> El {
        let spans = &self.0.spans;
        let [x, y, w, h] = piece.rect;
        let element = element
            .key(piece_key(&spans.id, &piece.span.id, piece.index))
            .absolute_frac(x, y)
            .w_frac(w)
            .h_frac(h)
            .motion(Spring::NONE)
            .transition(Transition::none());
        let fixed = piece.span.disabled;
        let element = if fixed {
            element
        } else {
            element.children(self.handles(sheet, piece))
        };
        // A span is one thing with one name, however many pieces it has.
        if piece.index > 0 {
            return element;
        }
        let element = selected(element, self.is_active(piece))
            .role("option")
            .role_description(spans.item.as_str())
            .label((spans.label)(&piece.span));
        if fixed && !spans.disabled && spans.change.is_some() {
            element.description("Locked")
        } else {
            element
        }
    }

    /// Whether the next key acts on this span.
    pub fn is_active(&self, piece: &Piece) -> bool {
        self.0.model.board.active() == Some(&piece.span.id)
    }

    /// What the pointer or the keyboard is doing to this span. A press that has
    /// not moved yet does nothing.
    pub fn action(&self, piece: &Piece) -> Option<Action> {
        let board = &self.0.model.board;
        let busy = board.is_carrying() || board.is_dragging();
        board.action(&piece.span.id).filter(|_| busy)
    }

    /// Strips over the ends of a span that show it can be resized there.
    fn handles(&self, sheet: usize, piece: &Piece) -> Vec<El> {
        let Some(sheet) = self.0.spans.sheets.get(sheet) else {
            return Vec::new();
        };
        let (reach, zero) = (sheet.reach, Some(0.0));
        let strip = |first: bool| match sheet.options.axis {
            Axis::Vertical => {
                let (top, bottom) = if first { (zero, None) } else { (None, zero) };
                let strip = el().pin(zero, top, zero, bottom).h(reach);
                strip.max_h_frac(0.25).cursor(Cursor::ResizeNs)
            }
            Axis::Horizontal => {
                let (left, right) = if first { (zero, None) } else { (None, zero) };
                let strip = el().pin(left, zero, right, zero).w(reach);
                strip.max_w_frac(0.25).cursor(Cursor::ResizeEw)
            }
        };
        let start = piece.starts.then(|| strip(true));
        let end = piece.ends.then(|| strip(false));
        start.into_iter().chain(end).collect()
    }

    fn cursor(&self, sheet: usize) -> Cursor {
        let board = &self.0.model.board;
        let mut pieces = board.pieces(sheet).into_iter();
        let action = pieces.find_map(|piece| board.action(&piece.span.id));
        let sheet = self.0.spans.sheets.get(sheet);
        match (action, sheet.map(|sheet| sheet.options.axis)) {
            (None, _) | (_, None) => Cursor::Default,
            (Some(Action::Move | Action::Delete), _) => Cursor::Grabbing,
            (Some(Action::Draw | Action::Resize), Some(Axis::Vertical)) => Cursor::ResizeNs,
            (Some(Action::Draw | Action::Resize), Some(Axis::Horizontal)) => Cursor::ResizeEw,
        }
    }

    fn focus(&self, s: &mut S, inside: bool, tx: &mut Tx) {
        let model = (self.0.get)(s);
        model.sync();
        let effects = if !inside && model.board.is_carrying() {
            model.board.cancel()
        } else if inside && tx.focus_visible() {
            let seen = model.shared.seen(&model.area);
            model.board.enter(seen)
        } else {
            return;
        };
        model.carry_out(effects, tx);
    }

    fn apply(&self, s: &mut S, effects: Vec<Effect>, tx: &mut Tx) {
        for effect in effects {
            match effect {
                Effect::Ask(change) => {
                    let answer = match &self.0.spans.change {
                        Some(handler) => handler(s, &change, tx),
                        None => Err(String::new()),
                    };
                    let model = (self.0.get)(s);
                    let after = model.board.settle(answer);
                    model.carry_out(after, tx);
                }
                Effect::Open(id) => {
                    if let Some(open) = &self.0.spans.open {
                        open(s, &id, tx);
                    }
                }
                Effect::Say(..) | Effect::Reveal(..) => {
                    (self.0.get)(s).carry_out(vec![effect], tx);
                }
            }
        }
    }

    fn press(&self, s: &mut S, sheet: usize, at: Point, tx: &mut Tx) {
        tx.focus(self.id().to_owned(), false);
        let model = (self.0.get)(s);
        model.sync();
        let effects = model.board.press(sheet, at);
        model.carry_out(effects, tx);
    }

    fn drag(&self, s: &mut S, sheet: usize, drag: &Drag, tx: &mut Tx) {
        tx.instant();
        let at = local(drag);
        match drag.phase {
            Phase::Down => self.press(s, sheet, at, tx),
            Phase::Move => {
                let model = (self.0.get)(s);
                model.sync();
                let sheets = self.0.spans.sheets.len();
                let drawn = |board: &Board| {
                    let pieces = (0..sheets).map(|sheet| board.pieces(sheet));
                    (board.is_dragging(), pieces.collect::<Vec<_>>())
                };
                let before = drawn(&model.board);
                model.drag_to(sheet, at);
                if drawn(&model.board) == before {
                    tx.live_only();
                }
                if model.board.is_dragging() {
                    model.follow(sheet, at, tx);
                }
            }
            Phase::Up => {
                let model = (self.0.get)(s);
                model.sync();
                model.pull.stop();
                let effects = if drag.cancelled() {
                    model.board.cancel()
                } else {
                    // The last move may not have been reported.
                    model.drag_to(sheet, at);
                    model.board.release()
                };
                self.apply(s, effects, tx);
            }
        }
    }

    /// A finger scrolls sideways here, and up and down by Rune. A tap clicks.
    fn tap(&self, s: &mut S, sheet: usize, drag: &mut Drag, tx: &mut Tx) {
        let model = (self.0.get)(s);
        match drag.phase {
            Phase::Down => {
                tx.live_only();
                drag.data = model.area.offset()[0];
            }
            Phase::Move => {
                tx.live_only();
                let moved = if drag.direction() == Direction::Rtl {
                    -drag.dx
                } else {
                    drag.dx
                };
                let to = drag.data - moved;
                let to = to.clamp(0.0, model.area.reach(Side::Horizontal));
                tx.scroll_to_x(view_key(self.id()), to);
            }
            Phase::Up => {
                if drag.cancelled() || drag.dx.hypot(drag.dy) > TAP {
                    tx.live_only();
                    if !drag.cancelled() {
                        tx.fling(view_key(self.id()), [drag.velocity()[0], 0.0]);
                    }
                    return;
                }
                tx.instant();
                self.press(s, sheet, local(drag), tx);
                let effects = (self.0.get)(s).board.release();
                self.apply(s, effects, tx);
            }
        }
    }

    /// Returns whether the key did something here.
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "leave unrelated keys to Rune"
    )]
    fn key(&self, s: &mut S, event: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = modifiers(event.mods);
        if mods.alt || mods.command {
            return false;
        }
        let shift = mods.shift;
        let rtl = tx.key_direction() == Direction::Rtl;
        let arrow = |arrow: Arrow| BoardKey::Arrow {
            arrow: arrow.inline(rtl),
            shift,
        };
        let key = match &event.key {
            Key::Up => arrow(Arrow::Up),
            Key::Down => arrow(Arrow::Down),
            Key::Left => arrow(Arrow::Left),
            Key::Right => arrow(Arrow::Right),
            _ if shift => return false,
            Key::Home => BoardKey::Home,
            Key::End => BoardKey::End,
            Key::PageUp => return self.page(s, -1.0, tx),
            Key::PageDown => return self.page(s, 1.0, tx),
            Key::Enter => BoardKey::Enter,
            Key::Escape => BoardKey::Escape,
            Key::Delete | Key::Backspace => BoardKey::Delete,
            Key::Text(text) if text == " " => BoardKey::Space,
            Key::Text(text) if text == "n" => BoardKey::New,
            _ => return false,
        };
        // One press picks up, and a repeat of it must not drop again.
        let moves = matches!(key, BoardKey::Arrow { .. } | BoardKey::Home | BoardKey::End);
        if !moves && tx.key_repeat() {
            return key != BoardKey::Escape;
        }
        let model = (self.0.get)(s);
        model.sync();
        let Some(effects) = model.board.key(key) else {
            return false;
        };
        tx.instant();
        self.apply(s, effects, tx);
        true
    }

    /// Scroll by a screen and keep a strip of the last one.
    fn page(&self, s: &mut S, by: f32, tx: &mut Tx) -> bool {
        let model = (self.0.get)(s);
        let Inset { top, bottom, .. } = self.0.spans.inset;
        let (from, room) = (model.area.offset()[1], model.area.view()[1] - top - bottom);
        let to = (from + by * room * PAGE).clamp(0.0, model.area.reach(Side::Vertical));
        let moves = (to - from).abs() > f32::EPSILON;
        if moves {
            tx.scroll_to_y(view_key(self.id()), to);
        }
        moves
    }
}

/// The pointer on the sheet, from where a line starts.
fn local(drag: &Drag) -> Point {
    if drag.direction() == Direction::Rtl {
        [drag.w - drag.x, drag.y]
    } else {
        [drag.x, drag.y]
    }
}
