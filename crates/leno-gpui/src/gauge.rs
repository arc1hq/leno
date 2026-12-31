//! Report a value within a range. Give the element an ID and an accessible name.

use gpui::{Div, Role, SharedString, Stateful, prelude::*};
use leno::pattern::progress::Progress;

/// A level that can rise and fall, such as storage in use. `text` replaces the
/// number in announcements.
pub fn meter(
    element: Stateful<Div>,
    value: Progress,
    text: Option<impl Into<SharedString>>,
) -> Stateful<Div> {
    ranged(element.role(Role::Meter), value, text)
}

/// How far a task has come. An unknown amount carries no range.
pub fn progress(
    element: Stateful<Div>,
    value: Progress,
    text: Option<impl Into<SharedString>>,
) -> Stateful<Div> {
    ranged(element.role(Role::ProgressIndicator), value, text)
}

fn ranged(
    element: Stateful<Div>,
    range: Progress,
    text: Option<impl Into<SharedString>>,
) -> Stateful<Div> {
    let Some(value) = range.value() else {
        return element;
    };
    let (min, max) = (range.min(), range.max());
    element
        .aria_numeric_value(value)
        .aria_min_numeric_value(min.min(max))
        .aria_max_numeric_value(max.max(min))
        .when_some(text, Stateful::aria_value)
}
