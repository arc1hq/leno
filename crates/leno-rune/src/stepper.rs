//! Steps of a task in one Tab stop. Build a [`Stepper`] from your state for
//! each render, then bind the list, its items and the button in each item.

use crate::{button, tabs::Orientation};
pub use leno::pattern::stepper::{Mark, State, Status, Step, Stepper, state_text};
use rune::{Current, El, FocusGroupAxis, Tx};

/// Bind the list around the steps. Arrow keys skip disabled steps, but not the
/// ones that are still out of reach.
pub fn list(element: El, orientation: Orientation) -> El {
    let (orientation, axis) = match orientation {
        Orientation::Horizontal => (rune::Orientation::Horizontal, FocusGroupAxis::Horizontal),
        Orientation::Vertical => (rune::Orientation::Vertical, FocusGroupAxis::Vertical),
    };
    element
        .role("list")
        .orientation(orientation)
        .focus_group()
        .focus_group_axis(axis)
        .no_focus_follows()
}

/// Bind one step, with its button and anything else about it.
pub fn item<K>(element: El, stepper: &Stepper<K>, at: usize) -> El {
    element
        .role("listitem")
        .position_in_set(at + 1, stepper.steps().len())
}

/// Bind the button that goes to a step. `words` say its state, such as
/// [`state_text`]. Give the element a key and the step's name. `send` receives
/// the key of a step that people can reach, and never the current one.
pub fn button<S: 'static, K: Clone + 'static>(
    element: El,
    stepper: &Stepper<K>,
    at: usize,
    words: impl Into<String>,
    send: impl Fn(&mut S, &K, &mut Tx) + 'static,
) -> El {
    let Some(state) = stepper.state(at) else {
        return element.disabled(true);
    };
    let status = if state.disabled {
        button::Status::Disabled
    } else if state.locked {
        button::Status::Unavailable
    } else {
        button::Status::Enabled
    };
    let to = stepper.press(at).cloned();
    let element = element.description(words).focus_selected(state.current);
    let element = if state.current {
        element.current(Current::Step)
    } else {
        element
    };
    button::bind(element, status, move |s, tx| {
        if let Some(to) = &to {
            send(s, to, tx);
        }
    })
}
