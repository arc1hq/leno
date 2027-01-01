//! Move through pages. Build [`Pages`] from your state for each render, then
//! bind the landmark, the page buttons and the two that turn.

use crate::button::{self, Status};
pub use leno::pattern::pagination::{Count, Item, Pages, page_count};
use rune::{Current, El, Tx};

/// The button before or after the page numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Turn {
    Previous,
    Next,
}

impl Turn {
    fn target(self, pages: Pages) -> Option<usize> {
        match self {
            Self::Previous => pages.previous(),
            Self::Next => pages.next(),
        }
    }

    /// Whether the button can be used. It keeps focus at the end of the pages.
    pub fn status(self, pages: Pages, disabled: bool) -> Status {
        if disabled {
            Status::Disabled
        } else if self.target(pages).is_none() {
            Status::Unavailable
        } else {
            Status::Enabled
        }
    }
}

/// Bind the landmark around every control. Each control is a Tab stop.
pub fn root(element: El) -> El {
    element.role("navigation")
}

/// Bind the button of one page number. Name the element with words, such as
/// “Page 3”.
pub fn page<S: 'static>(
    element: El,
    pages: Pages,
    page: usize,
    disabled: bool,
    send: impl Fn(&mut S, usize, &mut Tx) + 'static,
) -> El {
    let element = if page == pages.page() {
        element.current(Current::Page)
    } else {
        element
    };
    let status = if disabled {
        Status::Disabled
    } else {
        Status::Enabled
    };
    go(element, status, pages.press(page), send)
}

pub fn turn<S: 'static>(
    element: El,
    pages: Pages,
    turn: Turn,
    disabled: bool,
    send: impl Fn(&mut S, usize, &mut Tx) + 'static,
) -> El {
    let status = turn.status(pages, disabled);
    go(element, status, turn.target(pages), send)
}

fn go<S: 'static>(
    element: El,
    status: Status,
    to: Option<usize>,
    send: impl Fn(&mut S, usize, &mut Tx) + 'static,
) -> El {
    button::bind(element, status, move |s, tx| {
        if let Some(to) = to {
            send(s, to, tx);
        }
    })
}

/// Bind text about the current page, such as “Page 3 of 12”. Assistive
/// technology reads it when it changes.
pub fn status(element: El, words: impl Into<String>) -> El {
    element.role("status").label(words.into())
}
