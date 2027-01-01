// SPDX-License-Identifier: MIT-0

//! A field for a time of day, typed one part at a time.

use leno_rune::date_field::{Date, Rules};
pub use leno_rune::date_field::{
    ENGLISH, Event, Format, Model, Names, Part, Piece, Problem, Time, Value,
};

use super::field::{Field, field_options};
pub use super::segments::End;
use super::segments::{Segments, segment_options};
use super::style::Part as Style;

/// Keep the [`Model`] in application state. Give it
/// [`Format::time`] for AM and PM, or [`Format::time_24`]. Add seconds with
/// [`Format::with_seconds`].
#[must_use]
pub struct TimeInput<'a> {
    field: Field<'a>,
    box_style: Option<Style<'a>>,
    line: Segments<'a>,
}

impl<'a> TimeInput<'a> {
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: None,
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
