// SPDX-License-Identifier: MIT-0

//! A field for a time of day, typed one part at a time.

use gpui::{SharedString, StyleRefinement};
use leno_gpui::date_field::{Date, Rules};
pub use leno_gpui::date_field::{
    DateField as Model, ENGLISH, Event, Format, Names, Part, Piece, Problem, Time, Value,
};

use super::{
    field::{Field, field_options},
    segments::{Segments, segment_options},
};

/// Keep the model entity in the view, and subscribe to its [`Event`]. Give it
/// [`Format::time`] for AM and PM, or [`Format::time_24`]. Add seconds with
/// [`Format::with_seconds`].
#[must_use]
pub struct TimeInput {
    field: Field,
    box_style: StyleRefinement,
    line: Segments,
}

impl TimeInput {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            // A time has no use for today.
            line: Segments::new(Rules::new(Date::MIN)),
        }
    }

    field_options!();

    /// The earliest time allowed.
    pub fn min(mut self, min: Time) -> Self {
        self.line.rules.min = Some(min.into());
        self
    }

    /// The latest time allowed.
    pub fn max(mut self, max: Time) -> Self {
        self.line.rules.max = Some(max.into());
        self
    }

    segment_options!();
}
