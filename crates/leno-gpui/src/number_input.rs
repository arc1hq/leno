//! A field that holds a number people can type or step. Keep an
//! [`Entity<NumberInput>`] in the view and subscribe to [`Event`]. On each render
//! call [`NumberInput::configure`], then bind the text and the two buttons.

use std::time::Duration;

use gpui::{
    AccessibleAction, App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    KeyDownEvent, MouseButton, Role, Stateful, Task, Window, accesskit::ActionData, prelude::*,
};
pub use leno::pattern::number::{Number, Step};
use leno::{
    Ms,
    behavior::hold::{Effect, Hold, Input as Press, Pointer, Source},
};
use web_time::Instant;

use crate::input::{self, Editor, Input};

const DELAY: Ms = Ms(500);
const MOUSE: Source = Source::Pointer {
    kind: Pointer::Mouse,
    id: 0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The value changed. Typing settles on Return and when focus leaves.
    Change,
    /// Return was pressed. It follows the change it settled.
    Submit,
}

/// Model for one field. It holds the value and the editor of the text.
pub struct NumberInput {
    editor: Entity<Editor>,
    number: Number,
    value: Option<f64>,
    fixed: bool,
    hold: Hold,
    held: Step,
    origin: Instant,
    repeat: Option<Task<()>>,
}

impl EventEmitter<Event> for NumberInput {}

impl Focusable for NumberInput {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl NumberInput {
    pub fn new(value: Option<f64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let number = Number::new();
        let editor = cx.new(|cx| {
            let mut editor = Editor::new(shown(value, number), window, cx);
            editor.set_filter(move |text| number.allows(text));
            editor
        });
        cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            input::Event::Change => cx.notify(),
            input::Event::Focus(false) => this.settle(window, cx),
            input::Event::Focus(true) => {}
            input::Event::Submit => {
                this.settle(window, cx);
                cx.emit(Event::Submit);
            }
        })
        .detach();
        let mut hold = Hold::repeat();
        hold.delay = DELAY;
        Self {
            editor,
            number,
            value,
            fixed: false,
            hold,
            held: Step::Up,
            origin: cx.background_executor().now(),
            repeat: None,
        }
    }

    /// The settled value. An empty field has none.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Replace the value and any text in progress, without an event.
    pub fn set(&mut self, value: Option<f64>, window: &mut Window, cx: &mut Context<Self>) {
        self.value = value;
        self.show(window, cx);
        cx.notify();
    }

    pub fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    /// The value the field would keep if editing ended now.
    pub fn draft(&self, cx: &App) -> Option<f64> {
        let text = self.editor.read(cx).text();
        if text == shown(self.value, self.number) {
            self.value
        } else {
            self.number.settle(text, self.value)
        }
    }

    /// Set the limits and format. `fixed` keeps every step from changing the
    /// value, for a field that is disabled or read only.
    pub fn configure(
        model: &Entity<Self>,
        number: Number,
        fixed: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let this = model.read(cx);
        if this.number == number && this.fixed == fixed {
            return;
        }
        model.update(cx, |this, cx| {
            if this.fixed != fixed {
                this.fixed = fixed;
                this.press(Press::Disabled(fixed), window, cx);
            }
            if this.number != number {
                let text = this.editor.read(cx).text();
                let typing = text != shown(this.value, this.number) && number.allows(text);
                this.number = number;
                this.editor.update(cx, |editor, _| {
                    editor.set_filter(move |text| number.allows(text));
                });
                if !typing {
                    this.show(window, cx);
                }
                cx.notify();
            }
        });
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = shown(self.value, self.number);
        self.editor.update(cx, |editor, cx| {
            if editor.text() != text {
                editor.set_text(text, window, cx);
            }
        });
    }

    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.draft(cx);
        self.take(to, window, cx);
    }

    fn take(&mut self, to: Option<f64>, window: &mut Window, cx: &mut Context<Self>) {
        let changed = to.map(f64::to_bits) != self.value.map(f64::to_bits);
        self.value = to;
        self.show(window, cx);
        if changed {
            cx.emit(Event::Change);
        }
        cx.notify();
    }

    fn step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.draft(cx);
        if !self.fixed && self.number.can(from, step) {
            self.take(self.number.step_by(from, step), window, cx);
        }
    }

    /// Whether a step would change the value.
    pub fn can(&self, step: Step, cx: &App) -> bool {
        !self.fixed && self.number.can(self.draft(cx), step)
    }

    fn now(&self, cx: &App) -> Ms {
        let elapsed = cx.background_executor().now().duration_since(self.origin);
        Ms::secs(elapsed.as_secs_f64())
    }

    fn press(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.now(cx);
        for effect in self.hold.on(press, now) {
            match effect {
                Effect::Step { .. } => {
                    self.step(self.held, window, cx);
                    if !self.can(self.held, cx) {
                        self.hold.on(Press::StopRepeating, now);
                    }
                }
                Effect::Begin(_) | Effect::Hold { .. } | Effect::Click(_) | Effect::End { .. } => {}
            }
        }
        self.repeat = self.hold.wake_at().map(|due| {
            let wait = Duration::from(due.since(self.now(cx)));
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(wait).await;
                // A released button drops this task.
                let _ = this.update_in(cx, |this, window, cx| {
                    this.press(Press::Wake, window, cx);
                });
            })
        });
    }

    /// Bind the text. `input` carries the field's name and state.
    pub fn input(
        model: &Entity<Self>,
        input: Input,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let this = model.read(cx);
        let (editor, number, value) = (this.editor.clone(), this.number, this.draft(cx));
        let fixed = this.fixed;
        let keys = model.clone();
        let element = input
            .centered(true)
            .on_key(move |event, window, cx| {
                let step = key(event);
                if let Some(step) = step {
                    keys.update(cx, |this, cx| this.step(step, window, cx));
                }
                step.is_some()
            })
            .build(&editor, window, cx)
            .role(Role::SpinButton)
            .aria_numeric_value_step(number.increment())
            .when_some(value, Stateful::aria_numeric_value)
            .when_some(number.min(), Stateful::aria_min_numeric_value)
            .when_some(number.max(), Stateful::aria_max_numeric_value);
        if fixed {
            return element;
        }
        let nudge = |step| {
            let model = model.clone();
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                model.update(cx, |this, cx| this.step(step, window, cx));
            }
        };
        element
            .on_a11y_action(AccessibleAction::Increment, nudge(Step::Up))
            .on_a11y_action(AccessibleAction::Decrement, nudge(Step::Down))
    }

    /// Bind a button that steps once when pressed and repeats while held. It stays
    /// out of the Tab order and leaves focus where it is. Give it an accessible name.
    pub fn button(
        model: &Entity<Self>,
        step: Step,
        element: Stateful<Div>,
        cx: &App,
    ) -> Stateful<Div> {
        let element = element.role(Role::Button);
        let element = if model.read(cx).can(step, cx) {
            element
        } else {
            element.aria_description("Disabled")
        };
        let send = |press| {
            let model = model.clone();
            move |window: &mut Window, cx: &mut App| {
                model.update(cx, |this, cx| this.press(press, window, cx));
            }
        };
        let down = model.clone();
        let (up, out) = (send(Press::Up(MOUSE)), send(Press::Up(MOUSE)));
        let click = model.clone();
        element
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                down.update(cx, |this, cx| {
                    this.held = step;
                    if this.can(step, cx) {
                        let source = MOUSE;
                        this.press(
                            Press::Down {
                                source,
                                at: [0.; 2],
                            },
                            window,
                            cx,
                        );
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| up(window, cx))
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| out(window, cx))
            .on_click(move |event, window, cx| match event {
                // The press already stepped.
                ClickEvent::Mouse(_) => {}
                ClickEvent::Keyboard(_) | ClickEvent::Touch(_) => {
                    click.update(cx, |this, cx| this.step(step, window, cx));
                }
            })
    }
}

fn shown(value: Option<f64>, number: Number) -> String {
    value.map_or_else(String::new, |value| number.format(value))
}

fn key(event: &KeyDownEvent) -> Option<Step> {
    let mods = event.keystroke.modifiers;
    if mods.control || mods.platform || mods.alt || mods.function {
        return None;
    }
    match event.keystroke.key.as_str() {
        "up" if mods.shift => Some(Step::PageUp),
        "down" if mods.shift => Some(Step::PageDown),
        "up" => Some(Step::Up),
        "down" => Some(Step::Down),
        "pageup" => Some(Step::PageUp),
        "pagedown" => Some(Step::PageDown),
        _ => None,
    }
}
