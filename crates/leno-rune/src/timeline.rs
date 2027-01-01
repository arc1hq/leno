//! Events in order, in one Tab stop. Controls inside an event keep their own
//! Tab stops and keys.

pub use leno::pattern::timeline::{Line, Place, places};
use rune::{El, FocusGroupAxis, Orientation};

/// Bind the list around the events and headings. Up, Down, Home and End move
/// between events.
pub fn list(element: El) -> El {
    element
        .role("list")
        .orientation(Orientation::Vertical)
        .focus_group()
        .focus_group_axis(FocusGroupAxis::Vertical)
        .no_focus_follows()
}

/// Bind one event of `count`. `time` is when it happened, in words. Give the
/// element a key.
pub fn event(
    element: El,
    at: usize,
    count: usize,
    name: impl Into<String>,
    time: Option<&str>,
) -> El {
    let element = element
        .role("listitem")
        .focusable(true)
        .label(name.into())
        .position_in_set(at + 1, count);
    match time {
        Some(time) => element.description(time),
        None => element,
    }
}

/// Bind a heading above the events that share it.
pub fn heading(element: El, name: impl Into<String>) -> El {
    element.role("heading").level(3).label(name.into())
}
