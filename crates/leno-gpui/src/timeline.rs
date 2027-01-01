//! Events in order, in one Tab stop. [`bind`] gives each event its focus handle
//! for this render. Controls inside an event keep their own Tab stops and keys.

use std::any::Any;

use gpui::{
    AnyElement, App, Div, ElementId, Role, SharedString, Stateful, Text, Window, prelude::*,
};
use leno::behavior::roving::Orientation;
pub use leno::pattern::timeline::{Line, Place, places};

use crate::toolbar::{Item, Stops, Toolbar};

/// The events of one render.
#[must_use]
pub struct Events {
    stops: Stops,
    count: usize,
}

/// Up, Down, Home and End move between the events with these keys.
pub fn bind(
    id: impl Into<ElementId>,
    keys: impl IntoIterator<Item = SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Events {
    let items = keys.into_iter().map(|key| Item { key, enabled: true });
    let items: Vec<_> = items.collect();
    let bar = Toolbar::new(id).orientation(Orientation::Vertical);
    Events {
        stops: bar.clamped().stops(&items, window, cx),
        count: items.len(),
    }
}

impl Events {
    /// Bind the list around the events and headings.
    pub fn list(&self, element: Stateful<Div>, name: impl Into<SharedString>) -> Stateful<Div> {
        element
            .role(Role::List)
            .aria_label(name)
            .aria_orientation(gpui::Orientation::Vertical)
    }

    /// Bind one event. `time` is when it happened, in words.
    pub fn event(
        &self,
        at: usize,
        element: Stateful<Div>,
        name: impl Into<SharedString>,
        time: Option<SharedString>,
    ) -> Stateful<Div> {
        let element = element
            .role(Role::ListItem)
            .aria_label(name)
            .aria_position_in_set(at + 1)
            .aria_size_of_set(self.count)
            .when_some(time, Stateful::aria_description);
        self.stops.bind(at, element)
    }

    /// Whether the event has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, at: usize, window: &Window) -> bool {
        self.stops.is_focus_visible(at, window)
    }
}

/// Prepare what an event shows below its title. Plain text gets this id, without
/// which a screen reader does not find it. Other elements keep their own.
pub fn content(id: impl Into<ElementId>, content: impl IntoElement) -> AnyElement {
    let element = content.into_element();
    let any: &dyn Any = &element;
    let text = match any.downcast_ref::<&'static str>() {
        Some(text) => Some(SharedString::from(*text)),
        None => any.downcast_ref::<SharedString>().cloned(),
    };
    match text {
        Some(text) => Text::new(id.into(), text).into_any_element(),
        None => element.into_any_element(),
    }
}

/// Bind a heading above the events that share it.
pub fn heading(element: Stateful<Div>, name: impl Into<SharedString>) -> Stateful<Div> {
    element.role(Role::Heading).aria_level(3).aria_label(name)
}
