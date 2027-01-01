//! Steps of a task in one Tab stop. [`bind`] gives each step its focus handle
//! for this render. Then bind the list, its items and the button in each item.

use gpui::{App, Div, ElementId, Role, SharedString, Stateful, Window, prelude::*};
pub use leno::behavior::roving::Orientation;
pub use leno::pattern::stepper::{Mark, State, Status, Step, Stepper, state_text};

use crate::{
    choices,
    toolbar::{Item, Stops, Toolbar},
};

/// The steps of one render.
#[must_use]
pub struct Steps {
    stepper: Stepper<SharedString>,
    stops: Stops,
    orientation: Orientation,
}

/// Tab enters at the current step. Arrow keys skip disabled steps, but not the
/// ones that are still out of reach. `rtl` mirrors them in a horizontal list.
pub fn bind(
    id: impl Into<ElementId>,
    stepper: Stepper<SharedString>,
    orientation: Orientation,
    rtl: bool,
    window: &mut Window,
    cx: &mut App,
) -> Steps {
    let items = stepper.steps().iter().map(|step| Item {
        key: step.key.clone(),
        enabled: !step.disabled,
    });
    let items: Vec<_> = items.collect();
    let bar = Toolbar::new(id).orientation(orientation).rtl(rtl).clamped();
    let bar = match stepper.steps().get(stepper.current()) {
        Some(step) => bar.enter_at(step.key.clone()),
        None => bar,
    };
    Steps {
        stops: bar.stops(&items, window, cx),
        stepper,
        orientation,
    }
}

impl Steps {
    pub fn stepper(&self) -> &Stepper<SharedString> {
        &self.stepper
    }

    /// Bind the list around the steps.
    pub fn list(&self, element: Stateful<Div>, name: impl Into<SharedString>) -> Stateful<Div> {
        element
            .role(Role::List)
            .aria_label(name)
            .aria_orientation(match self.orientation {
                Orientation::Horizontal => gpui::Orientation::Horizontal,
                Orientation::Vertical => gpui::Orientation::Vertical,
            })
    }

    /// Bind one step, with its button and anything else about it.
    pub fn item(&self, at: usize, element: Stateful<Div>) -> Stateful<Div> {
        element
            .role(Role::ListItem)
            .aria_position_in_set(at + 1)
            .aria_size_of_set(self.stepper.steps().len())
    }

    /// Bind the button that goes to a step. `words` say its state, such as
    /// [`state_text`]. Put the step's name on the element. `on_go` receives the
    /// key of a step that people can reach, and never the current one.
    pub fn button(
        &self,
        at: usize,
        element: Stateful<Div>,
        words: impl Into<SharedString>,
        on_go: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let Some(state) = self.stepper.state(at) else {
            return element;
        };
        let status = if state.disabled {
            leno::Status::Disabled
        } else if state.locked {
            leno::Status::Unavailable
        } else {
            leno::Status::Enabled
        };
        let to = self.stepper.press(at).cloned();
        let button = choices::button(element, status, move |_, window, cx| {
            if let Some(to) = &to {
                on_go(to, window, cx);
            }
        });
        self.stops.bind(at, button.aria_description(words))
    }
}
