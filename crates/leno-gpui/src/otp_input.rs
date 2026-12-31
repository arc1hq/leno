//! A short code typed into slots. The whole code is one text field for the
//! keyboard, input methods and assistive technology. Keep an [`Entity<OtpInput>`]
//! in the view and subscribe to [`Event`]. On each render call
//! [`OtpInput::configure`], then bind the slots and the field around them.

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, ClickEvent, ClipboardItem, Context, Div, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, Pixels,
    Point, Role, SharedString, Stateful, Task, UTF16Selection, Window, canvas, prelude::*,
};
pub use leno::pattern::otp::Kind;
use leno::pattern::otp::{Act, Code, Move, Outcome};

use crate::input::describe;

const BLINK: Duration = Duration::from_millis(530);
const BULLET: &str = "\u{2022}";

/// What a field reports. Read the code from [`OtpInput::value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Change,
    /// Every slot has just been filled. It follows the change that filled the last one.
    Complete,
    /// Return was pressed.
    Submit,
}

/// What a field takes. `masked` keeps the code out of the clipboard and
/// assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub length: usize,
    pub kind: Kind,
    pub masked: bool,
    pub disabled: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            length: 6,
            kind: Kind::default(),
            masked: false,
            disabled: false,
        }
    }
}

/// One slot to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The character, or a bullet when the code is masked.
    pub text: SharedString,
    /// The next character goes here.
    pub active: bool,
    /// The blinking caret is on. Only an empty slot has one.
    pub caret: bool,
}

/// Model for one field. It holds the code and the slot that takes the next character.
pub struct OtpInput {
    code: Code,
    at: usize,
    rules: Rules,
    /// Text an input method is still composing.
    marked: String,
    focus: FocusHandle,
    slots: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    caret: bool,
    blink: Option<Task<()>>,
}

impl EventEmitter<Event> for OtpInput {}

impl Focusable for OtpInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl OtpInput {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |this, _, cx| this.restart(cx))
            .detach();
        cx.on_blur(&focus, window, |this, window, cx| {
            this.blink = None;
            this.unmark_text(window, cx);
            cx.notify();
        })
        .detach();
        let rules = Rules::default();
        Self {
            code: Code::new(rules.length, rules.kind),
            at: 0,
            rules,
            marked: String::new(),
            focus,
            slots: Rc::default(),
            caret: true,
            blink: None,
        }
    }

    /// The characters so far, without gaps.
    pub fn value(&self) -> String {
        self.code.value()
    }

    pub fn is_complete(&self) -> bool {
        self.code.complete()
    }

    /// Replace the code without an event. Characters the field refuses are left out.
    pub fn set(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.code.set(value);
        self.marked.clear();
        self.at = self.code.reach();
        self.changed(window, cx);
    }

    /// Apply the length and the characters of this render to the code.
    pub fn configure(model: &Entity<Self>, rules: Rules, window: &mut Window, cx: &mut App) {
        if model.read(cx).rules != rules {
            model.update(cx, |this, cx| {
                let value = this.value();
                this.code = Code::new(rules.length, rules.kind);
                this.code.set(&value);
                this.at = this.code.land(this.at);
                this.rules = rules;
                this.slots.borrow_mut().clear();
                this.changed(window, cx);
            });
        }
        let focus = &model.read(cx).focus;
        if rules.disabled && focus.is_focused(window) {
            window.blur(cx);
        }
    }

    pub fn slots(&self, window: &Window) -> Vec<Slot> {
        let focused = self.focus.is_focused(window);
        let mut marked = self.marked.chars();
        let slot = |at| {
            let c = if at < self.at { None } else { marked.next() };
            let c = c.or_else(|| self.code.slot(at));
            let text = match c {
                Some(_) if self.rules.masked => BULLET.into(),
                Some(c) => c.to_string().into(),
                None => SharedString::default(),
            };
            let active = focused && at == self.at;
            Slot {
                caret: active && text.is_empty() && self.caret,
                text,
                active,
            }
        };
        (0..self.code.length()).map(slot).collect()
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus);
        if self.focus.is_focused(window) {
            self.restart(cx);
        }
        cx.notify();
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        self.caret = true;
        self.blink = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let tick = this.update(cx, |this, cx| {
                    this.caret = !this.caret;
                    cx.notify();
                });
                if tick.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn apply(&mut self, at: usize, act: Act<'_>, window: &mut Window, cx: &mut Context<Self>) {
        let Outcome {
            changed,
            complete,
            refused: _,
            focus,
        } = self.code.apply(at, act);
        self.at = focus;
        if changed {
            cx.emit(Event::Change);
        }
        if complete {
            cx.emit(Event::Complete);
        }
        self.changed(window, cx);
    }

    fn land(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        window.request_virtual_keyboard();
        self.unmark_text(window, cx);
        self.at = self.code.land(at);
        self.changed(window, cx);
    }

    fn slot_at(&self, point: Point<Pixels>) -> usize {
        let slots = self.slots.borrow();
        let distance = |slot: &Bounds<Pixels>| (slot.center().x - point.x).abs();
        let nearest = (0..slots.len()).min_by_key(|at| slots.get(*at).map(distance));
        nearest.unwrap_or(0)
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.prefer_character_input || !self.marked.is_empty() {
            return false;
        }
        let mods = event.keystroke.modifiers;
        let whole = mods.control || mods.platform || mods.alt;
        let act = match event.keystroke.key.as_str() {
            "left" if whole => Act::Move(Move::First),
            "right" if whole => Act::Move(Move::End),
            "home" | "up" => Act::Move(Move::First),
            "end" | "down" => Act::Move(Move::End),
            "left" => Act::Move(Move::Back),
            "right" => Act::Move(Move::Forward),
            "backspace" | "delete" if whole => Act::EraseAll,
            "backspace" => Act::Erase,
            "delete" => Act::Delete,
            "enter" if !mods.modified() => {
                if !event.is_held {
                    cx.emit(Event::Submit);
                }
                return true;
            }
            key if mods.secondary(cx) && !mods.alt => return self.command(key, window, cx),
            _ => return false,
        };
        self.apply(self.at, act, window, cx);
        true
    }

    fn command(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "c" => {
                if !self.rules.masked && self.code.slot(0).is_some() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value()));
                }
            }
            "v" if !cfg!(target_family = "wasm") => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.apply(self.at, Act::Paste(&text), window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// The code with any composition in place.
    fn text(&self) -> String {
        let value = self.value();
        let (head, tail) = value.split_at_checked(self.at).unwrap_or((&value, ""));
        if self.marked.is_empty() {
            return value;
        }
        let tail: String = tail.chars().skip(1).collect();
        format!("{head}{}{tail}", self.marked)
    }

    /// The filled active slot is selected, so that any keyboard replaces it.
    fn selection(&self) -> Range<usize> {
        let marked = self.marked.encode_utf16().count();
        if marked > 0 {
            return self.at + marked..self.at + marked;
        }
        self.at..self.at + usize::from(self.code.slot(self.at).is_some())
    }

    /// The field around the slots, which `children` holds in reading order.
    /// Give it an ID and an accessible name.
    pub fn control(
        model: &Entity<Self>,
        element: Stateful<Div>,
        required: bool,
        error: &str,
        description: &str,
        cx: &App,
    ) -> Stateful<Div> {
        let this = model.read(cx);
        let disabled = this.rules.disabled;
        let state = if disabled { "Disabled" } else { "" };
        let description = describe(state, required, error, description);
        let value = this.value();
        let (role, value) = if this.rules.masked {
            (Role::PasswordInput, BULLET.repeat(value.len()))
        } else {
            (Role::TextInput, value)
        };
        let element = element
            .role(role)
            .aria_value(value)
            .when(!description.is_empty(), |el| {
                el.aria_description(description)
            });
        if disabled {
            return element;
        }
        let (keys, press, tap) = (model.clone(), model.clone(), model.clone());
        let (focus, input) = (this.focus.clone(), model.clone());
        element
            .track_focus(&this.focus)
            .cursor_text()
            .relative()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, cx| {
                        let handler = ElementInputHandler::new(bounds, input);
                        window.handle_input(&focus, handler, cx);
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                press.update(cx, |this, cx| {
                    let at = this.slot_at(event.position);
                    this.land(at, window, cx);
                });
            })
            .on_click(move |event, window, cx| match event {
                ClickEvent::Mouse(_) | ClickEvent::Keyboard(_) => {}
                ClickEvent::Touch(touch) => tap.update(cx, |this, cx| {
                    let at = this.slot_at(touch.position);
                    this.land(at, window, cx);
                }),
            })
            .on_key_down(move |event, window, cx| {
                if keys.update(cx, |this, cx| this.key(event, window, cx)) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
    }

    /// Bind the face of one slot, for presses and input methods to find it.
    pub fn slot(model: &Entity<Self>, at: usize, element: Div, cx: &App) -> Div {
        let slots = model.read(cx).slots.clone();
        let measure = move |bounds, _: &mut Window, _: &mut App| {
            let mut slots = slots.borrow_mut();
            if slots.len() <= at {
                slots.resize(at + 1, Bounds::default());
            }
            if let Some(slot) = slots.get_mut(at) {
                *slot = bounds;
            }
        };
        element.relative().child(
            canvas(measure, |_, (), _, _| {})
                .absolute()
                .inset_0()
                .size_full(),
        )
    }
}

impl EntityInputHandler for OtpInput {
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        !self.rules.disabled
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
        let text = units.get(range.clone())?;
        let text = if self.rules.masked {
            BULLET.repeat(text.len())
        } else {
            String::from_utf16_lossy(text)
        };
        *adjusted = Some(range);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let usable = !ignore_disabled || !self.rules.disabled;
        usable.then(|| UTF16Selection {
            range: self.selection(),
            reversed: false,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marked.is_empty() && range != self.selection() {
            self.at = self.code.land(range.start);
            self.changed(window, cx);
        }
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.marked.encode_utf16().count();
        (marked > 0).then(|| self.at..self.at + marked)
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = std::mem::take(&mut self.marked);
        if !text.is_empty() {
            self.apply(self.at, Act::Paste(&text), window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rules.disabled {
            return;
        }
        let composed = !std::mem::take(&mut self.marked).is_empty();
        let range = range.filter(|_| !composed);
        let range = range.unwrap_or_else(|| self.selection());
        if range.len() > 1 {
            // Take the range out first. The rest closes up as after a deletion.
            let was = self.value();
            let kept = was.chars().enumerate();
            let kept = kept.filter(|(at, _)| !range.contains(at));
            let kept: String = kept.map(|(_, c)| c).collect();
            self.code.set(&kept);
            self.at = self.code.land(range.start);
            if text.is_empty() {
                if self.value() != was {
                    cx.emit(Event::Change);
                }
                self.changed(window, cx);
                return;
            }
        }
        let act = if !text.is_empty() {
            let several = text.chars().nth(1).is_some();
            let at = if range.len() > 1 {
                self.at
            } else {
                range.start
            };
            let act = if several {
                Act::Paste(text)
            } else {
                Act::Type(text)
            };
            self.apply(at, act, window, cx);
            return;
        } else if composed || range.is_empty() {
            self.changed(window, cx);
            return;
        } else {
            Act::Erase
        };
        self.apply(self.at, act, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.rules.disabled {
            text.clone_into(&mut self.marked);
            self.changed(window, cx);
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let slots = self.slots.borrow();
        let slot = slots.get(range.start).or(slots.last());
        Some(slot.copied().unwrap_or(bounds))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.code.land(self.slot_at(point)))
    }
}
