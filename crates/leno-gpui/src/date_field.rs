//! A date, a time or both, typed one part at a time. Each part is a spin button
//! inside one group. Keep an [`Entity<DateField>`] in the view and subscribe to
//! [`Event`]. On each render call [`DateField::configure`], draw
//! [`DateField::pieces`], and bind each part, the group and the box around it.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

use gpui::{
    AccessibleAction, App, Bounds, ClickEvent, ClipboardItem, Context, Div, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    Pixels, Point, Role, ScrollHandle, Stateful, UTF16Selection, WeakEntity, Window,
    accesskit::ActionData, canvas, point, prelude::*, px,
};
pub use leno::pattern::date_field::{Format, Part, Piece, Problem, Rules, Segment, Value, Way};
pub use leno::util::date::{Date, DateTime, ENGLISH, Names, Time};
use leno::{
    Status,
    behavior::roving::{Arrow, Key, KeyEvent, Modifiers},
    pattern::date_field::{self as core, Input, Outcome},
};

use crate::input::describe;

const PARTS: [Part; 7] = [
    Part::Year,
    Part::Month,
    Part::Day,
    Part::Hour,
    Part::Minute,
    Part::Second,
    Part::Period,
];

type Places = Rc<RefCell<[Option<Bounds<Pixels>>; 7]>>;

/// The space a pressed or focused part keeps from the end of a narrow box.
const MARGIN: Pixels = px(2.);

/// An ID for one part, such as `due-month`.
pub fn key(id: &str, part: Part) -> String {
    let part = match part {
        Part::Year => "year",
        Part::Month => "month",
        Part::Day => "day",
        Part::Hour => "hour",
        Part::Minute => "minute",
        Part::Second => "second",
        Part::Period => "period",
    };
    format!("{id}-{part}")
}

/// What a field reports. Read the value from [`DateField::value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The value is new. To refuse it, [`DateField::set`] the old one.
    Change,
    /// Focus entered or left the field. It stays quiet between two parts.
    Focus(bool),
    /// Return was pressed. It follows the change it settled.
    Submit,
}

/// Model for one field. It holds the parts and the one that keys go to.
pub struct DateField {
    field: core::DateField,
    /// Nothing until the first render configures it.
    rules: Option<Rules>,
    /// Text an input method is still composing for the active part.
    marked: String,
    focus: [FocusHandle; 7],
    places: Places,
    /// Of the box, where this field is the first one in it.
    scroll: ScrollHandle,
    /// Bring the active part into view on the next render.
    follow: Cell<bool>,
    inside: bool,
    /// A field that is being corrected keeps its error, and one that is being
    /// filled in has none yet.
    revealed: bool,
    before: Option<WeakEntity<Self>>,
    after: Option<WeakEntity<Self>>,
}

impl EventEmitter<Event> for DateField {}

/// The first part.
impl Focusable for DateField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        let first = self.field.format().parts().next().unwrap_or(Part::Year);
        self.handle(first).clone()
    }
}

impl DateField {
    pub fn new(
        format: Format,
        value: Option<Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = PARTS.map(|part| {
            let focus = cx.focus_handle().tab_stop(true);
            cx.on_focus(&focus, window, move |this, window, cx| {
                this.entered(part, window, cx);
            })
            .detach();
            cx.on_blur(&focus, window, move |this, window, cx| {
                this.left(part, window, cx);
            })
            .detach();
            focus
        });
        Self {
            field: core::DateField::new(format, value),
            rules: None,
            marked: String::new(),
            focus,
            places: Rc::default(),
            scroll: ScrollHandle::new(),
            follow: Cell::default(),
            inside: false,
            revealed: true,
            before: None,
            after: None,
        }
    }

    /// Nothing while a part is empty. A part that may take another digit holds
    /// its change back until the next key settles it.
    pub fn value(&self) -> Option<Value> {
        self.field.value()
    }

    /// Replace the value and any text in progress, without an event.
    pub fn set(&mut self, value: Option<Value>, window: &mut Window, cx: &mut Context<Self>) {
        let next = core::DateField::new(self.field.format().clone(), value);
        let same =
            next.value() == self.field.value() && next.text(&ENGLISH) == self.field.text(&ENGLISH);
        if same && self.marked.is_empty() {
            return;
        }
        let active = self.field.active();
        self.field = next;
        self.marked.clear();
        self.revealed = true;
        self.field.activate(active);
        self.changed(window, cx);
    }

    pub fn format(&self) -> &Format {
        self.field.format()
    }

    /// Change the format and keep the value as far as it fits. Focus moves on
    /// when its part is gone.
    pub fn set_format(&mut self, format: Format, window: &mut Window, cx: &mut Context<Self>) {
        if format == *self.field.format() {
            return;
        }
        let focused = self.is_focused(window);
        self.field.set_format(format);
        self.marked.clear();
        *self.places.borrow_mut() = [None; 7];
        if focused {
            self.handle(self.field.active()).clone().focus(window, cx);
        }
        self.changed(window, cx);
    }

    /// Whether no part holds anything.
    pub fn is_empty(&self) -> bool {
        self.marked.is_empty() && self.field.is_empty()
    }

    /// Whether focus is on one of the parts.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.iter().any(|focus| focus.is_focused(window))
    }

    /// Why the value is not valid, once it is time to say so: after focus left
    /// the field or Return was pressed, and from then on until it is right. A paste
    /// that was no date or time says so at once.
    pub fn problem(&self) -> Option<Problem> {
        let rules = self.rules.as_ref()?;
        let problem = self.field.problem(rules)?;
        let shown = self.revealed || problem == Problem::Unreadable;
        (shown && rules.status == Status::Enabled).then_some(problem)
    }

    /// Empty every part, as a clear button does. Move focus to the field then.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        self.run(Input::Clear, window, cx);
        self.run(Input::Enter(Way::Ahead), window, cx);
    }

    /// Set what the app allows in this render.
    pub fn configure(model: &Entity<Self>, rules: Rules, window: &mut Window, cx: &mut App) {
        let disabled = rules.status == Status::Disabled;
        model.update(cx, |this, _| {
            if rules.status != Status::Enabled {
                this.marked.clear();
            }
            this.rules = Some(rules);
            this.before = None;
            this.after = None;
        });
        if disabled && model.read(cx).is_focused(window) {
            window.blur(cx);
        }
    }

    /// Let a start and an end read as one control: typing, arrows and Backspace
    /// go from one to the other, and a pasted range fills both. Call it after both are configured.
    pub fn pair(start: &Entity<Self>, end: &Entity<Self>, cx: &mut App) {
        let (before, after) = (start.downgrade(), end.downgrade());
        start.update(cx, |this, _| this.after = Some(after));
        end.update(cx, |this, _| this.before = Some(before));
    }

    /// The names of this render's rules.
    pub fn names(&self) -> &Names {
        self.rules.as_ref().map_or(&ENGLISH, Rules::words)
    }

    /// The parts and the text between them, to draw in this order. A part is
    /// active only while it has focus.
    pub fn pieces(&self, window: &Window) -> Vec<Piece> {
        let names = self.names();
        let mut pieces = self.field.pieces(names);
        for piece in &mut pieces {
            if let Piece::Segment(segment) = piece {
                if segment.active && !self.marked.is_empty() {
                    segment.text.clone_from(&self.marked);
                    segment.empty = false;
                }
                segment.active = self.handle(segment.part).is_focused(window);
            }
        }
        pieces
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "There is one handle for each of the seven parts"
    )]
    fn handle(&self, part: Part) -> &FocusHandle {
        &self.focus[part as usize]
    }

    fn status(&self) -> Status {
        let status = self.rules.as_ref().map(|rules| rules.status);
        status.unwrap_or(Status::Disabled)
    }

    fn changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow.set(true);
        window.notify_text_input_changed(self.handle(self.field.active()));
        cx.notify();
    }

    fn run(&mut self, input: Input<'_>, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(rules) = &self.rules else {
            return Outcome::default();
        };
        // A refused paste shows by itself, and says nothing about the value.
        let invalid = |field: &core::DateField| {
            let problem = field.problem(rules);
            problem.is_some_and(|problem| problem != Problem::Unreadable)
        };
        let wrong = invalid(&self.field);
        let outcome = self.field.on(input, rules);
        self.revealed = match input {
            Input::Blur | Input::Commit => true,
            Input::Key(_)
            | Input::Type(_)
            | Input::Backspace
            | Input::Delete
            | Input::Clear
            | Input::Paste(_)
            | Input::Focus(_)
            | Input::Enter(_) => self.revealed && wrong && invalid(&self.field),
        };
        if outcome.changed {
            cx.emit(Event::Change);
        }
        self.changed(window, cx);
        outcome
    }

    /// Run an input and move focus along with it.
    fn act(&mut self, input: Input<'_>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let outcome = self.run(input, window, cx);
        let beside = match outcome.leave {
            Some(Way::Back) => self.before.as_ref(),
            Some(Way::Ahead) => self.after.as_ref(),
            None => None,
        };
        if let Some((way, beside)) = outcome.leave.zip(beside.and_then(WeakEntity::upgrade)) {
            beside.update(cx, |beside, cx| {
                if beside.status() != Status::Disabled {
                    beside.run(Input::Enter(way), window, cx);
                    beside
                        .handle(beside.field.active())
                        .clone()
                        .focus(window, cx);
                }
            });
        } else if let Some(part) = outcome.focus {
            self.handle(part).clone().focus(window, cx);
        }
        outcome.handled
    }

    /// Paste a date, or both dates of a range into a start and an end.
    fn pasted(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (at_end, beside) = match (&self.before, &self.after) {
            (Some(start), _) => (true, start.upgrade()),
            (None, end) => (false, end.as_ref().and_then(WeakEntity::upgrade)),
        };
        let beside = beside.filter(|beside| beside.read(cx).status() == Status::Enabled);
        let today = self.rules.as_ref().map(|rules| rules.today);
        let ends = beside.zip(today).and_then(|(beside, today)| {
            let ends = self.format().read_range(text, self.names(), today)?;
            Some((beside, ends))
        });
        let Some((beside, (start, end))) = ends.filter(|_| self.status() == Status::Enabled) else {
            self.act(Input::Paste(text), window, cx);
            return;
        };
        let (own, other) = if at_end { (end, start) } else { (start, end) };
        beside.update(cx, |beside, cx| {
            beside.marked.clear();
            beside.run(Input::Paste(&other.to_string()), window, cx);
            // Nobody is in that field, so it may say what is wrong.
            beside.run(Input::Blur, window, cx);
        });
        self.act(Input::Paste(&own.to_string()), window, cx);
    }

    /// Keep what an input method had typed before focus goes elsewhere.
    fn settle_marked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = std::mem::take(&mut self.marked);
        if !text.is_empty() {
            self.run(Input::Type(&text), window, cx);
        }
    }

    fn entered(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        if part != self.field.active() {
            self.settle_marked(window, cx);
        }
        self.run(Input::Focus(part), window, cx);
        if !self.inside {
            self.inside = true;
            cx.emit(Event::Focus(true));
        }
    }

    fn left(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        let mut others = PARTS.iter().filter(|other| **other != part);
        let moved = others.any(|other| self.handle(*other).is_focused(window));
        if moved && window.is_window_active() {
            return;
        }
        self.settle_marked(window, cx);
        self.run(Input::Blur, window, cx);
        if self.inside {
            self.inside = false;
            cx.emit(Event::Focus(false));
        }
    }

    fn land(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        if part != self.field.active() {
            self.settle_marked(window, cx);
            self.run(Input::Focus(part), window, cx);
        }
        self.handle(part).clone().focus(window, cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.prefer_character_input || !self.marked.is_empty() {
            return false;
        }
        let mods = event.keystroke.modifiers;
        let whole = mods.control || mods.platform || mods.alt;
        let key = match event.keystroke.key.as_str() {
            "left" => Key::Arrow(Arrow::Left),
            "right" => Key::Arrow(Arrow::Right),
            "up" => Key::Arrow(Arrow::Up),
            "down" => Key::Arrow(Arrow::Down),
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "home" => Key::Home,
            "end" => Key::End,
            "backspace" | "delete" if whole => return self.act(Input::Clear, window, cx),
            "backspace" => return self.act(Input::Backspace, window, cx),
            "delete" => return self.act(Input::Delete, window, cx),
            "enter" if !mods.modified() => {
                if !event.is_held {
                    self.act(Input::Commit, window, cx);
                    cx.emit(Event::Submit);
                }
                return true;
            }
            key if mods.secondary(cx) && !mods.alt => return self.command(key, window, cx),
            _ => return false,
        };
        let event = KeyEvent {
            modifiers: Modifiers {
                command: mods.control || mods.platform,
                shift: mods.shift,
                alt: mods.alt,
            },
            rtl: self.field.format().is_rtl(),
            ..KeyEvent::new(key)
        };
        self.act(Input::Key(event), window, cx)
    }

    fn command(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "c" | "x" => {
                let names = self.names();
                if let Some(text) = self.field.text(names) {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    if key == "x" {
                        self.act(Input::Clear, window, cx);
                    }
                }
            }
            "v" if !cfg!(target_family = "wasm") => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.pasted(&text, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// The group around the parts. Give it an ID and an accessible name.
    pub fn control(
        model: &Entity<Self>,
        element: Stateful<Div>,
        required: bool,
        error: &str,
        description: &str,
        cx: &App,
    ) -> Stateful<Div> {
        let state = match model.read(cx).status() {
            Status::Enabled => "",
            Status::ReadOnly => "Read only",
            Status::Disabled => "Disabled",
            Status::Unavailable => "Unavailable",
            Status::Busy => "Busy",
        };
        let description = describe(state, required, error, description);
        element
            .role(Role::Group)
            .when(!description.is_empty(), |el| {
                el.aria_description(description)
            })
    }

    /// Bind the face of one part. Give it an ID. The text inside is yours to
    /// draw, and [`Segment::widest`] tells how much room to keep for it.
    pub fn segment(
        model: &Entity<Self>,
        segment: &Segment,
        element: Stateful<Div>,
        cx: &App,
    ) -> Stateful<Div> {
        let this = model.read(cx);
        let part = segment.part;
        let element = element
            .role(Role::SpinButton)
            .aria_label(segment.name.clone())
            .aria_value(segment.value_text.clone())
            .aria_min_numeric_value(f64::from(segment.min))
            .aria_max_numeric_value(f64::from(segment.max))
            .aria_numeric_value_step(1.)
            .when_some(segment.value, |el, value| {
                el.aria_numeric_value(f64::from(value))
            });
        let status = this.status();
        if status == Status::Disabled {
            return element.aria_description("Disabled");
        }
        let focus = this.handle(part).clone();
        let (keys, input, places) = (model.clone(), model.clone(), this.places.clone());
        let element = element
            .track_focus(&focus)
            .relative()
            .child(
                canvas(
                    move |bounds, _, _| {
                        if let Some(place) = places.borrow_mut().get_mut(part as usize) {
                            *place = Some(bounds);
                        }
                    },
                    move |bounds, (), window, cx| {
                        let handler = ElementInputHandler::new(bounds, input);
                        window.handle_input(&focus, handler, cx);
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_key_down(move |event, window, cx| {
                if keys.update(cx, |this, cx| this.key(event, window, cx)) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
        if status != Status::Enabled {
            return element;
        }
        let step = |arrow| {
            let model = model.clone();
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                model.update(cx, |this, cx| {
                    this.land(part, window, cx);
                    let key = KeyEvent::new(Key::Arrow(arrow));
                    this.act(Input::Key(key), window, cx);
                });
            }
        };
        element
            .on_a11y_action(AccessibleAction::Increment, step(Arrow::Up))
            .on_a11y_action(AccessibleAction::Decrement, step(Arrow::Down))
    }

    /// Bind the box around one field, or around a start and an end. A press
    /// lands on the nearest part, also in the padding and between two parts. A box
    /// too narrow for its parts scrolls to the one with focus.
    pub fn beside(
        models: &[Entity<Self>],
        element: Stateful<Div>,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let element = match models.first() {
            Some(first) => {
                let scroll = &first.read(cx).scroll;
                show_active(models, scroll, window, cx);
                element
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(scroll)
            }
            None => element,
        };
        let usable = |model: &&Entity<Self>| model.read(cx).status() != Status::Disabled;
        let models: Rc<[Entity<Self>]> = models.iter().filter(usable).cloned().collect();
        if models.is_empty() {
            return element;
        }
        let tap = models.clone();
        element
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                press(&models, event.position, window, cx);
            })
            .on_click(move |event, window, cx| match event {
                ClickEvent::Mouse(_) | ClickEvent::Keyboard(_) => {}
                ClickEvent::Touch(touch) => press(&tap, touch.position, window, cx),
            })
    }

    /// The part closest to a point, and how far it is.
    fn nearest(&self, point: Point<Pixels>) -> Option<(Pixels, Part)> {
        let places = self.places.borrow();
        let parts = self.field.format().parts();
        let far = parts.filter_map(|part| {
            let place = (*places.get(part as usize)?)?;
            let x = (place.left() - point.x).max(point.x - place.right());
            let y = (place.top() - point.y).max(point.y - place.bottom());
            Some((x.max(px(0.)) + y.max(px(0.)), part))
        });
        far.min_by(|(a, _), (b, _)| a.cmp(b))
    }

    /// What the active part holds, for an input method.
    fn text(&self) -> String {
        if !self.marked.is_empty() {
            return self.marked.clone();
        }
        let names = self.names();
        let pieces = self.field.pieces(names).into_iter();
        let text = pieces.filter_map(|piece| match piece {
            Piece::Segment(segment) if segment.active && !segment.empty => Some(segment.text),
            Piece::Segment(_) | Piece::Text(_) => None,
        });
        text.collect()
    }
}

/// Scroll the part with focus into view, or back to the start without one.
fn show_active(models: &[Entity<DateField>], scroll: &ScrollHandle, window: &Window, cx: &App) {
    let models = || models.iter().map(|model| model.read(cx));
    if models().filter(|model| model.follow.take()).count() == 0 {
        return;
    }
    let Some(model) = models().find(|model| model.is_focused(window)) else {
        scroll.set_offset(Point::default());
        return;
    };
    let place = model.places.borrow();
    let Some(place) = place.get(model.field.active() as usize).copied().flatten() else {
        return;
    };
    let room = scroll.bounds();
    let before = (room.left() - place.left() + MARGIN).max(px(0.));
    let after = (place.right() - room.right() + MARGIN).max(px(0.));
    let by = if before <= px(0.) { -after } else { before };
    scroll.set_offset(scroll.offset() + point(by, px(0.)));
}

fn press(models: &[Entity<DateField>], point: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let near = models.iter().filter_map(|model| {
        let (far, part) = model.read(cx).nearest(point)?;
        Some((far, part, model))
    });
    let near = near.min_by(|(a, ..), (b, ..)| a.cmp(b));
    if let Some((_, part, model)) = near {
        model.update(cx, |this, cx| {
            this.land(part, window, cx);
            if this.status() == Status::Enabled {
                window.request_virtual_keyboard();
            }
        });
    }
}

/// An input method sees only the active part, always selected as a whole, so
/// that any keyboard replaces it.
impl EntityInputHandler for DateField {
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.status() == Status::Enabled
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text().encode_utf16().count())
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let units: Vec<u16> = self.text().encode_utf16().collect();
        let end = range.end.min(units.len());
        let range = range.start.min(end)..end;
        let text = String::from_utf16_lossy(units.get(range.clone())?);
        *adjusted = Some(range);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if ignore_disabled && self.status() != Status::Enabled {
            return None;
        }
        let end = self.text().encode_utf16().count();
        let start = if self.marked.is_empty() { 0 } else { end };
        Some(UTF16Selection {
            range: start..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.marked.encode_utf16().count();
        (marked > 0).then_some(0..marked)
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = std::mem::take(&mut self.marked);
        if !text.is_empty() {
            self.act(Input::Type(&text), window, cx);
        }
    }

    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.marked.clear();
            self.pasted(&text, window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composed = !std::mem::take(&mut self.marked).is_empty();
        if !text.is_empty() {
            self.act(Input::Type(text), window, cx);
        } else if composed || range.is_some_and(|range| range.is_empty()) {
            self.changed(window, cx);
        } else {
            self.act(Input::Backspace, window, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.status() == Status::Enabled {
            text.clone_into(&mut self.marked);
            self.changed(window, cx);
        }
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let places = self.places.borrow();
        let place = places.get(self.field.active() as usize).copied();
        Some(place.flatten().unwrap_or(bounds))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(0)
    }
}
