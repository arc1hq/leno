// SPDX-License-Identifier: MIT-0

//! A field for a date, or a date with a time, typed one part at a time.

use std::rc::Rc;

use gpui::{SharedString, StyleRefinement};
use leno_gpui::date_field::Rules;
pub use leno_gpui::date_field::{
    Date, DateField as Model, DateTime, ENGLISH, Event, Format, Names, Part, Piece, Problem, Time,
    Value,
};

use super::{
    field::{Field, field_options},
    segments::{Segments, segment_options},
};

/// Keep the model entity in the view, and subscribe to its [`Event`]. The
/// [`Format`] of the model says which parts there are, and their order.
#[must_use]
pub struct DateInput {
    field: Field,
    box_style: StyleRefinement,
    line: Segments,
}

impl DateInput {
    /// `today` is where an empty part starts when people step it.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>, today: Date) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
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
