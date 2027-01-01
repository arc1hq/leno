use std::rc::{Rc, Weak};

use gpui::{App, Global, KeyDownEvent, Modifiers, Window, WindowId};
use leno::{
    Reason,
    behavior::popup_controller::{FocusLocation, Interaction},
};

use super::{Popup, State};
use crate::held::{forget, is_held};

#[derive(Default)]
struct Stack(Vec<(WindowId, Weak<State>)>);

impl Global for Stack {}

impl Popup {
    pub(super) fn push(&self, window: &mut Window, cx: &mut App) {
        let id = window.window_handle().window_id();
        let stack = &mut cx.default_global::<Stack>().0;
        stack.retain(|(_, entry)| entry.strong_count() > 0);
        let priority = stack
            .iter()
            .rev()
            .find(|(win, _)| *win == id)
            .and_then(|(_, entry)| entry.upgrade())
            .map_or(1, |top| top.priority.get() + 1);
        self.0.priority.set(priority);
        stack.push((id, Rc::downgrade(&self.0)));
        let previous = if self.reason() == Reason::Imperative {
            window.focused(cx)
        } else {
            Some(self.trigger_focus().clone())
        };
        self.0.previous.replace(previous);
        let state = Rc::downgrade(&self.0);
        let listener = window.on_focus_out(&self.0.scope, cx, move |_, window, cx| {
            let state = state.clone();
            // Focus listeners run inside a draw, where a refresh is lost.
            window.defer(cx, move |window, cx| {
                if let Some(popup) = state.upgrade().map(Self).filter(Self::is_open) {
                    popup.focus_left(window, cx);
                }
            });
        });
        self.0.focus_guard.replace(Some(listener));
        forget(cx);
    }

    fn focus_left(&self, window: &mut Window, cx: &mut App) {
        if !self.0.scope.is_rendered(window) {
            self.close(window, cx);
            return;
        }
        if !self.is_top(window, cx)
            || self.0.scope.contains_focused(window, cx)
            || crate::toast::has_focus(window, cx)
        {
            return;
        }
        if self.is_page_usable() {
            return;
        }
        if self.is_modal() {
            self.focus_initial(window, cx);
        } else if !self.trigger_focus().is_focused(window) {
            self.interact(Interaction::Focus(FocusLocation::Outside), window, cx);
        }
    }

    pub(super) fn pop(&self, window: &mut Window, cx: &mut App) {
        self.0.focus_guard.take();
        let id = window.window_handle().window_id();
        let children = cx
            .default_global::<Stack>()
            .0
            .iter()
            .rev()
            .filter(|(win, _)| *win == id)
            .filter_map(|(_, entry)| entry.upgrade())
            .filter(|other| self.0.scope.contains(&other.trigger, window))
            .collect::<Vec<_>>();
        for child in children {
            Self(child).close(window, cx);
        }
        cx.default_global::<Stack>().0.retain(|(_, entry)| {
            entry.strong_count() > 0 && !entry.ptr_eq(&Rc::downgrade(&self.0))
        });
    }

    // Custom content stays mounted during an exit. Its own tab stops still
    // participate in GPUI traversal, so keep moving past the closing scope.
    pub(super) fn skip_exiting_panel(&self, window: &mut Window, cx: &mut App) {
        if self.0.focus_guard.borrow().is_some() {
            return;
        }
        let state = Rc::downgrade(&self.0);
        let guard = window.on_focus_in(&self.0.scope, cx, move |window, cx| {
            if let Some(popup) = state.upgrade().map(Self)
                && !popup.is_open()
                && popup.0.scope.contains_focused(window, cx)
            {
                let step = if window.modifiers().shift {
                    Window::focus_prev
                } else {
                    Window::focus_next
                };
                popup.advance(step, false, window, cx);
            }
        });
        self.0.focus_guard.replace(Some(guard));
    }

    pub(super) fn is_top(&self, window: &Window, cx: &App) -> bool {
        let id = window.window_handle().window_id();
        cx.try_global::<Stack>()
            .and_then(|stack| {
                stack
                    .0
                    .iter()
                    .rev()
                    .find(|(win, state)| *win == id && state.strong_count() > 0)
            })
            .is_some_and(|(_, state)| state.ptr_eq(&Rc::downgrade(&self.0)))
    }

    pub(super) fn focus_initial(&self, window: &mut Window, cx: &mut App) {
        let initial = self.0.initial.borrow();
        window.focus(initial.as_ref().unwrap_or(&self.0.scope), cx);
    }

    pub(super) fn restore_focus(&self, window: &mut Window, cx: &mut App) {
        let previous = self.0.previous.take();
        // The page behind was usable, and focus already moved on there.
        if self.0.rest.is_clear() && window.focused(cx).is_some() && !self.has_focus(window, cx) {
            return;
        }
        if self.reason() != Reason::FocusOut {
            let target = previous
                .as_ref()
                .filter(|handle| handle.is_rendered(window))
                .unwrap_or_else(|| self.trigger_focus());
            if target.is_rendered(window) {
                window.focus(target, cx);
            }
        }
    }

    pub(super) fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        if !self.is_top(window, cx) {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "escape" if !modifiers.modified() => {
                if !is_held(event, cx) && !self.cancel_hold(window) {
                    self.interact(Interaction::Escape, window, cx);
                }
            }
            "tab" if !modifiers.modified() || modifiers == Modifiers::shift() => {
                self.tab(modifiers.shift, window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    fn tab(&self, backwards: bool, window: &mut Window, cx: &mut App) {
        let step = if backwards {
            Window::focus_prev
        } else {
            Window::focus_next
        };
        step(window, cx);
        if self.0.scope.contains_focused(window, cx) {
            return;
        }
        if self.is_page_usable() {
            return;
        }
        if !self.is_modal() {
            window.focus(self.trigger_focus(), cx);
            if !backwards {
                self.advance(step, false, window, cx);
            }
            self.interact(Interaction::Focus(FocusLocation::Outside), window, cx);
            return;
        }
        self.advance(step, true, window, cx);
    }

    fn advance(
        &self,
        step: fn(&mut Window, &mut App),
        inside: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        step(window, cx);
        let first = window.focused(cx);
        while self.0.scope.contains_focused(window, cx) != inside {
            step(window, cx);
            if window.focused(cx) == first {
                if inside {
                    self.focus_initial(window, cx);
                } else {
                    window.blur(cx);
                }
                return;
            }
        }
    }
}
