//! Follows one press to its end, wherever the pointer goes.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, DispatchPhase, Hitbox, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Subscription, TouchDragEvent, TouchPhase, Window,
};
pub(crate) use leno::pattern::canvas::Button;

/// Every press has the same ID, since a window has one pointer.
pub(crate) const ID: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Down(Button),
    Move,
    Up,
    /// The system took the pointer away.
    Cancel,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Event {
    pub phase: Phase,
    pub at: leno::Point,
    pub modifiers: Modifiers,
}

/// Returns whether it took the event. The answer matters for a press only.
pub(crate) type Take = Rc<dyn Fn(Event, &mut Window, &mut App) -> bool>;

#[derive(Default)]
struct Held {
    button: Cell<Option<Button>>,
    escape: RefCell<Option<Subscription>>,
}

/// The press that something holds.
#[derive(Clone, Default)]
pub(crate) struct Pointer(Rc<Held>);

pub(crate) fn spot(at: Point<Pixels>) -> leno::Point {
    [at.x.as_f32(), at.y.as_f32()]
}

impl Pointer {
    pub fn is_down(&self) -> bool {
        self.0.button.get().is_some()
    }

    /// Forget the press, such as when what it held goes away.
    pub fn end(&self) {
        self.0.button.set(None);
        self.0.escape.take();
    }

    fn press(
        &self,
        button: Button,
        at: Point<Pixels>,
        modifiers: Modifiers,
        take: &Take,
        window: &mut Window,
        cx: &mut App,
    ) {
        let event = Event {
            phase: Phase::Down(button),
            at: spot(at),
            modifiers,
        };
        if self.is_down() || !take(event, window, cx) {
            return;
        }
        self.0.button.set(Some(button));
        // Escape ends the drag even when focus is elsewhere.
        let (pointer, take) = (self.clone(), take.clone());
        let target = window.window_handle().window_id();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape"
                && window.window_handle().window_id() == target
                && pointer.is_down()
            {
                pointer.end();
                let event = Event {
                    phase: Phase::Escape,
                    at: spot(window.mouse_position()),
                    modifiers: event.keystroke.modifiers,
                };
                take(event, window, cx);
                window.refresh();
                cx.stop_propagation();
            }
        });
        self.0.escape.replace(Some(escape));
        window.refresh();
        window.prevent_default();
        cx.stop_propagation();
    }

    fn send(
        &self,
        phase: Phase,
        at: Point<Pixels>,
        modifiers: Modifiers,
        take: &Take,
        window: &mut Window,
        cx: &mut App,
    ) {
        if phase != Phase::Move {
            self.end();
        }
        let event = Event {
            phase,
            at: spot(at),
            modifiers,
        };
        take(event, window, cx);
        window.refresh();
    }

    /// Start on a press over `hitbox` and follow it. Call it while painting.
    pub fn listen(&self, hitbox: &Hitbox, take: &Take, window: &mut Window) {
        let over = hitbox.clone();
        let over = move |window: &Window| over.is_hovered(window);
        self.listen_over(over, hitbox, take, window);
    }

    /// The same where parts of the element block the mouse: `over` says whether
    /// it is over any of them.
    pub fn listen_over(
        &self,
        over: impl Fn(&Window) -> bool + 'static,
        hitbox: &Hitbox,
        take: &Take,
        window: &mut Window,
    ) {
        window.on_mouse_event({
            let (this, take) = (self.clone(), take.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                let button = match event.button {
                    MouseButton::Left => Button::Primary,
                    MouseButton::Middle => Button::Middle,
                    MouseButton::Right | MouseButton::Navigate(_) => return,
                };
                if phase == DispatchPhase::Bubble && over(window) {
                    this.press(button, event.position, event.modifiers, &take, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (this, hitbox, take) = (self.clone(), hitbox.clone(), take.clone());
            move |event: &TouchDragEvent, phase, window, cx| {
                // A touch may follow a key, which leaves nothing hovered.
                if phase == DispatchPhase::Bubble
                    && event.phase == TouchPhase::Started
                    && hitbox.should_handle_scroll(window)
                {
                    let (at, modifiers) = (event.start_position, window.modifiers());
                    this.press(Button::Touch, at, modifiers, &take, window, cx);
                }
            }
        });
        self.follow(take, window);
    }

    fn follow(&self, take: &Take, window: &mut Window) {
        window.on_mouse_event({
            let (this, take) = (self.clone(), take.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                let pressed = match this.0.button.get() {
                    Some(Button::Primary) => MouseButton::Left,
                    Some(Button::Middle) => MouseButton::Middle,
                    Some(Button::Touch) | None => return,
                };
                if phase != DispatchPhase::Capture {
                    return;
                }
                // The button may have gone up outside the window.
                let phase = if event.pressed_button == Some(pressed) {
                    Phase::Move
                } else {
                    Phase::Up
                };
                this.send(phase, event.position, event.modifiers, &take, window, cx);
            }
        });
        window.on_mouse_event({
            let (this, take) = (self.clone(), take.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                let ours = match this.0.button.get() {
                    Some(Button::Primary) => event.button == MouseButton::Left,
                    Some(Button::Middle) => event.button == MouseButton::Middle,
                    Some(Button::Touch) | None => false,
                };
                if phase == DispatchPhase::Capture && ours {
                    this.send(
                        Phase::Up,
                        event.position,
                        event.modifiers,
                        &take,
                        window,
                        cx,
                    );
                }
            }
        });
        let (this, take) = (self.clone(), take.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || this.0.button.get() != Some(Button::Touch) {
                return;
            }
            let phase = match event.phase {
                TouchPhase::Started => return,
                TouchPhase::Moved => Phase::Move,
                TouchPhase::Ended => Phase::Up,
                TouchPhase::Cancelled => Phase::Cancel,
            };
            let modifiers = window.modifiers();
            this.send(phase, event.position, modifiers, &take, window, cx);
        });
    }
}
