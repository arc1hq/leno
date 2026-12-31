use std::rc::{Rc, Weak};

use gpui::{
    App, DispatchPhase, Global, Hitbox, KeyDownEvent, Modifiers, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, ScrollEvent, ScrollSource, TouchPhase, Window, WindowId,
};
use leno::behavior::swipe::{self, Release, Swipe, Wheel};

use super::{Direction, Input, Reason, State, Toasts, render::Card};

/// The stack each window last drew.
#[derive(Default)]
struct Stacks(Vec<(WindowId, Weak<State>)>);

impl Global for Stacks {}

/// Whether focus is on a toast, which a modal dialog leaves alone.
pub(crate) fn has_focus(window: &Window, cx: &App) -> bool {
    let id = window.window_handle().window_id();
    cx.try_global::<Stacks>().is_some_and(|stacks| {
        stacks
            .0
            .iter()
            .filter(|(target, _)| *target == id)
            .filter_map(|(_, state)| state.upgrade())
            .any(|state| state.scope.contains_focused(window, cx))
    })
}

impl Toasts {
    pub(super) fn wake(&self, cx: &mut App) {
        let now = self.now();
        self.send(Input::Wake, cx);
        self.swiped(swipe::Input::Wake { now }, cx);
    }

    pub(super) fn hover(&self, over: bool, cx: &mut App) {
        // A drag may leave the stack without collapsing it.
        let over = over || self.0.swipe.borrow().is_some();
        // The store forgets hover once its last toast closes.
        if self.0.over.replace(over) != over || (over && !self.is_expanded()) {
            self.send(Input::Hover(over), cx);
        }
    }

    fn begin(&self, id: &str, directions: &[Direction]) {
        let swipe = (id.to_owned(), Swipe::new(directions));
        if let Some((before, _)) = self.0.swipe.replace(Some(swipe)) {
            self.card(&before, Card::let_go);
        }
    }

    pub(super) fn grabbed(
        &self,
        id: &str,
        directions: &[Direction],
        event: &MouseDownEvent,
        cx: &mut App,
    ) {
        self.begin(id, directions);
        self.0.grab.set(Some(spot(event.position)));
        self.swiped(swipe::Input::Down { now: self.now() }, cx);
    }

    /// Returns whether the gesture belongs to the toast rather than what is below it.
    pub(super) fn scrolled(
        &self,
        id: &str,
        directions: &[Direction],
        event: &ScrollEvent,
        cx: &mut App,
    ) -> bool {
        if !event.delta.precise() || self.0.grab.get().is_some() {
            return false;
        }
        let phase = match event.touch_phase {
            TouchPhase::Started => Wheel::Began,
            TouchPhase::Moved => Wheel::Moved,
            TouchPhase::Ended => Wheel::Ended,
            TouchPhase::Cancelled => {
                self.swiped(swipe::Input::Cancel, cx);
                return true;
            }
        };
        if phase == Wheel::Began {
            // Two fingers moving down usually mean to scroll, so only a touch
            // may swipe vertically.
            let allowed: Vec<Direction> = directions
                .iter()
                .copied()
                .filter(|direction| {
                    event.source == ScrollSource::Touch
                        || matches!(direction, Direction::Left | Direction::Right)
                })
                .collect();
            self.begin(id, &allowed);
        } else if self
            .0
            .swipe
            .borrow()
            .as_ref()
            .is_none_or(|(on, _)| on != id)
        {
            return false;
        }
        let [dx, dy] = spot(event.delta.pixel_delta(gpui::px(0.)));
        let input = swipe::Input::Wheel {
            dx,
            dy,
            phase,
            now: self.now(),
        };
        self.swiped(input, cx)
    }

    /// Feed the current swipe. Returns whether it is moving its toast.
    fn swiped(&self, input: swipe::Input, cx: &mut App) -> bool {
        let Some((id, mut swipe)) = self.0.swipe.take() else {
            return false;
        };
        let taken = swipe.taking();
        let release = swipe.on(input);
        let taking = swipe.taking();
        let offset = swipe.offset();
        self.card(&id, |card| match release {
            None if taking => card.pull(offset),
            Some(Release::Back) => card.let_go(),
            None | Some(Release::Dismissed(..)) => {}
        });
        match release {
            None => {
                self.0.swipe.replace(Some((id, swipe)));
                self.schedule(cx);
            }
            Some(Release::Back) => {
                self.0.grab.take();
                self.schedule(cx);
            }
            Some(Release::Dismissed(direction, _)) => {
                self.0.grab.take();
                self.send(Input::Close(id, Reason::Swipe(direction)), cx);
            }
        }
        if taken || taking {
            self.later(cx, |_, window, _| window.refresh());
        }
        taken || taking
    }

    /// Watch the pointer over the whole stack, and a drag wherever it goes.
    pub(super) fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        window.on_mouse_event({
            let (toasts, hitbox) = (self.clone(), hitbox.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                if let Some([x, y]) = toasts.0.grab.get() {
                    let now = toasts.now();
                    let at = spot(event.position);
                    let input = if event.dragging() {
                        swipe::Input::Move {
                            dx: at[0] - x,
                            dy: at[1] - y,
                            now,
                        }
                    } else {
                        swipe::Input::Up { now }
                    };
                    toasts.swiped(input, cx);
                }
                toasts.hover(hitbox.is_hovered(window), cx);
            }
        });
        window.on_mouse_event({
            let (toasts, hitbox) = (self.clone(), hitbox.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && event.button == gpui::MouseButton::Left
                    && toasts.0.grab.get().is_some()
                {
                    toasts.swiped(swipe::Input::Up { now: toasts.now() }, cx);
                    toasts.hover(hitbox.is_hovered(window), cx);
                }
            }
        });
        let toasts = self.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                toasts.hover(false, cx);
            }
        });
    }

    /// F6 moves focus to the front toast from anywhere in the window.
    pub(super) fn catch_jump(&self, window: &Window, cx: &mut App) {
        if self.0.keys.borrow().is_some() {
            return;
        }
        let state = Rc::downgrade(&self.0);
        let target = window.window_handle().window_id();
        let caught = state.clone();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "f6"
                && !event.keystroke.modifiers.modified()
                && window.window_handle().window_id() == target
                && let Some(toasts) = caught.upgrade().map(Self)
                && !toasts.0.scope.contains_focused(window, cx)
                && toasts.0.store.borrow().front().is_some()
            {
                toasts.0.outside.replace(window.focused(cx));
                toasts.0.jumped.set(true);
                toasts.send(Input::Jump, cx);
                cx.stop_propagation();
            }
        });
        self.0.keys.replace(Some(keys));
        let stacks = &mut cx.default_global::<Stacks>().0;
        stacks.retain(|(_, entry)| entry.strong_count() > 0 && !entry.ptr_eq(&state));
        stacks.push((target, state));
    }

    pub(super) fn key(&self, id: &str, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let modifiers = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "escape" if !modifiers.modified() => {
                if !event.is_held {
                    self.send(Input::Close(id.to_owned(), Reason::Escape), cx);
                }
            }
            "tab"
                if self.0.jumped.get()
                    && (!modifiers.modified() || modifiers == Modifiers::shift()) =>
            {
                if modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                if !self.0.scope.contains_focused(window, cx) {
                    self.restore_focus(window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    pub(super) fn focus(&self, id: &str, window: &mut Window, cx: &mut App) {
        self.card(id, |card| card.focus.focus(window, cx));
    }

    pub(super) fn give_back(&self, window: &mut Window, cx: &mut App) {
        if self.0.scope.contains_focused(window, cx) {
            self.restore_focus(window, cx);
        }
    }

    fn restore_focus(&self, window: &mut Window, cx: &mut App) {
        self.0.jumped.set(false);
        let outside = self.0.outside.take();
        match outside.filter(|focus| focus.is_rendered(window)) {
            Some(focus) => focus.focus(window, cx),
            None => window.blur(cx),
        }
    }

    pub(super) fn focus_moved(&self, id: &str, window: &mut Window, cx: &mut App) {
        let mut inside = false;
        self.card(id, |card| {
            inside = card.focus.contains_focused(window, cx);
        });
        if inside && window.last_input_was_keyboard() {
            self.send(Input::FocusIn(id.to_owned()), cx);
        } else if inside {
            self.0.jumped.set(true);
        } else {
            self.send(Input::FocusOut(id.to_owned()), cx);
            if !self.0.scope.contains_focused(window, cx) {
                self.0.jumped.set(false);
            }
        }
    }

    /// React to what changed without an event.
    pub(super) fn sync(&self, window: &Window, cx: &mut App) {
        self.0.window.set(Some(window.window_handle()));
        let active = window.is_window_active();
        if self.0.active.replace(active) != active {
            self.send(Input::Window(active), cx);
        }
        if let Some(focus) = window.focused(cx)
            && !self.0.scope.contains(&focus, window)
        {
            self.0.outside.replace(Some(focus));
        }
    }
}

fn spot(at: gpui::Point<gpui::Pixels>) -> leno::Point {
    [at.x.as_f32(), at.y.as_f32()]
}

impl gpui::Focusable for Toasts {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.0.scope.clone()
    }
}
