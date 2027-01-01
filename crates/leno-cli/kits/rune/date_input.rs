// SPDX-License-Identifier: MIT-0

//! A field for a date, or a date with a time, typed one part at a time.

use std::rc::Rc;

use leno_rune::date_field::Rules;
pub use leno_rune::date_field::{
    Date, DateTime, ENGLISH, Event, Format, Model, Names, Part, Piece, Problem, Time, Value,
};

use super::field::{Field, field_options};
pub use super::segments::End;
use super::segments::{Segments, segment_options};
use super::style::Part as Style;

/// Keep the [`Model`] in application state. The
/// [`Format`] of the model says which parts there are, and their order.
#[must_use]
pub struct DateInput<'a> {
    field: Field<'a>,
    box_style: Option<Style<'a>>,
    line: Segments<'a>,
}

impl<'a> DateInput<'a> {
    /// `today` is where an empty part starts when people step it.
    pub fn new(key: impl Into<String>, name: impl Into<String>, today: Date) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: None,
            line: Segments::new(Rules::new(today)),
        }
    }

    field_options!();

    /// The first date allowed. A date takes its whole day, a date with a time
    /// counts to the second, and a time alone holds on every day.
    pub fn min(mut self, min: impl Into<Value>) -> Self {
        self.line.rules.min = Some(min.into());
        self
    }

    /// The last date allowed.
    pub fn max(mut self, max: impl Into<Value>) -> Self {
        self.line.rules.max = Some(max.into());
        self
    }

    /// Days between the limits that cannot be chosen.
    pub fn unavailable(mut self, unavailable: impl Fn(Date) -> bool + 'static) -> Self {
        self.line.rules.unavailable = Some(Rc::new(unavailable));
        self
    }

    segment_options!();
}
