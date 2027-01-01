//! Move through pages. [`bind`] gives each control its focus handle for this
//! render. Then bind the landmark, the page buttons and the two that turn.

use std::collections::HashMap;

use gpui::{
    App, Div, ElementId, FocusHandle, Role, SharedString, Stateful, Window, accesskit::Live,
    prelude::*,
};
pub use leno::pattern::pagination::{Count, Item, Pages, page_count};

use crate::{Status, choices};

/// The button before or after the page numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Turn {
    Previous,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Page(usize),
    Turn(Turn),
}

/// The controls of one render.
#[must_use]
pub struct Pager {
    pages: Pages,
    disabled: bool,
    handles: HashMap<Place, FocusHandle>,
}

/// Each control is a Tab stop. Focus on a page number that is no longer shown
/// moves to the current one.
pub fn bind(
    id: impl Into<ElementId>,
    pages: Pages,
    disabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> Pager {
    let id = (id.into(), "pages");
    let state = window.use_keyed_state(id, cx, |_, _| HashMap::<Place, FocusHandle>::new());
    let handles = state.update(cx, |before, cx| {
        let numbers = pages.items().into_iter().filter_map(|item| match item {
            Item::Page(page) => Some(Place::Page(page)),
            Item::GapBefore | Item::GapAfter | Item::Room => None,
        });
        let places = [Turn::Previous, Turn::Next].map(Place::Turn);
        let handles: HashMap<_, _> = places
            .into_iter()
            .chain(numbers)
            .map(|place| {
                let focus = before.remove(&place);
                (place, focus.unwrap_or_else(|| cx.focus_handle()))
            })
            .collect();
        if before.values().any(|focus| focus.is_focused(window))
            && let Some(current) = handles.get(&Place::Page(pages.page()))
        {
            current.focus(window, cx);
        }
        before.clone_from(&handles);
        handles
    });
    Pager {
        pages,
        disabled,
        handles,
    }
}

impl Pager {
    pub fn pages(&self) -> Pages {
        self.pages
    }

    /// Bind the landmark around every control.
    pub fn root(&self, element: Stateful<Div>, name: impl Into<SharedString>) -> Stateful<Div> {
        element.role(Role::Navigation).aria_label(name)
    }

    /// Bind the button of one page number. Name the element with words, such as
    /// “Page 3”.
    pub fn page(
        &self,
        page: usize,
        element: Stateful<Div>,
        on_go: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let current = page == self.pages.page();
        let to = self.pages.press(page);
        self.button(Place::Page(page), element, Status::Enabled, to, on_go)
            .when(current, |el| el.aria_description("Current page"))
    }

    /// Whether the button can be used. It keeps focus at the end of the pages.
    pub fn turn_status(&self, turn: Turn) -> Status {
        if self.disabled {
            Status::Disabled
        } else if self.target(turn).is_none() {
            Status::Unavailable
        } else {
            Status::Enabled
        }
    }

    pub fn turn(
        &self,
        turn: Turn,
        element: Stateful<Div>,
        on_go: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let (status, to) = (self.turn_status(turn), self.target(turn));
        self.button(Place::Turn(turn), element, status, to, on_go)
    }

    fn target(&self, turn: Turn) -> Option<usize> {
        match turn {
            Turn::Previous => self.pages.previous(),
            Turn::Next => self.pages.next(),
        }
    }

    fn button(
        &self,
        place: Place,
        element: Stateful<Div>,
        status: Status,
        to: Option<usize>,
        on_go: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let status = if self.disabled {
            Status::Disabled
        } else {
            status
        };
        let button = choices::button(element, status, move |_, window, cx| {
            if let Some(to) = &to {
                on_go(to, window, cx);
            }
        });
        match self.handles.get(&place) {
            Some(focus) if !self.disabled => button.track_focus(&focus.clone().tab_stop(true)),
            _ => button,
        }
    }
}

/// Bind text about the current page, such as “Page 3 of 12”. Assistive
/// technology reads it when it changes.
pub fn status(element: Stateful<Div>, words: impl Into<SharedString>) -> Stateful<Div> {
    element
        .role(Role::Status)
        .aria_label(words)
        .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite))
}
