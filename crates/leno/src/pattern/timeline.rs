#![doc = include_str!("../../docs/timeline.md")]

#[cfg(test)]
mod tests;

/// The line from one event to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Line {
    /// Nothing follows, or a heading comes next.
    #[default]
    None,
    Solid,
    /// What follows has not happened yet.
    Pending,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// Whether this event's heading goes above it.
    pub heading: bool,
    pub line: Line,
}

/// Place events that each have a heading or none, in the order they are shown.
///
/// A heading shows once for the events in a row that share it. An event
/// without one stays with the events before it. `pending` is about the last
/// event.
pub fn places<H: PartialEq>(
    headings: impl IntoIterator<Item = Option<H>>,
    pending: bool,
) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::new();
    let mut under = None;
    for heading in headings {
        let starts = heading.is_some() && heading != under;
        if starts {
            under = heading;
        } else if let Some(before) = places.last_mut() {
            before.line = Line::Solid;
        }
        places.push(Place {
            heading: starts,
            line: Line::None,
        });
    }
    if pending
        && let Some(before) = places.iter_mut().rev().nth(1)
        && before.line == Line::Solid
    {
        before.line = Line::Pending;
    }
    places
}
