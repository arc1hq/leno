// SPDX-License-Identifier: MIT-0

//! The fields of a date picker that people can type into.

use std::rc::Rc;

use super::calendar::{Date, DateRange, Options, Rules, Status, Value};
use super::segments::{End, Segments};
use leno_rune::date_field::{self, Format, Model, Part, Problem};

/// A start and an end, or only the first for one date.
#[derive(Clone, Debug)]
pub(crate) struct Typed {
    pub start: Model,
    pub end: Model,
    pub ranged: bool,
    /// The picker shows these fields and not a button.
    pub used: bool,
}

impl Typed {
    /// Fields that wait for [`Self::show`].
    pub fn new() -> Self {
        Self {
            start: Model::new(Format::date(), None),
            end: Model::new(Format::date(), None),
            ranged: false,
            used: false,
        }
    }

    /// Nothing changes for several dates, or for a format with a time, which a calendar
    /// cannot pick.
    pub fn show(&mut self, format: &Format, value: &Value) {
        let fits = format.has(Part::Day) && !format.has(Part::Hour);
        if fits && !matches!(value, Value::Multiple(_)) {
            self.start = Model::new(format.clone(), None);
            self.end = Model::new(format.clone(), None);
            self.ranged = matches!(value, Value::Range(_));
            self.used = true;
            self.fill(value);
        }
    }

    pub fn field(&mut self, end: End) -> &mut Model {
        match end {
            End::Start => &mut self.start,
            End::End => &mut self.end,
        }
    }

    /// Show a value in place of what is typed.
    pub fn fill(&mut self, value: &Value) {
        let mut dates = value.dates().into_iter().map(date_field::Value::from);
        self.start.set(dates.next());
        self.end.set(dates.next());
    }

    fn dates(&self) -> [Option<Date>; 2] {
        [&self.start, &self.end].map(|field| field.value()?.date())
    }

    /// The first date that is typed in full, allowed or not.
    pub fn date(&self) -> Option<Date> {
        self.dates().into_iter().flatten().next()
    }

    fn range(&self) -> Option<DateRange> {
        let [start, end] = self.dates();
        let (start, end) = (start?, end?);
        (start <= end).then(|| DateRange::new(start, end))
    }

    /// What people typed, or an empty value while it is not allowed.
    pub fn value(&self, rules: &Rules<'_>) -> Value {
        let (typed, empty) = if self.ranged {
            (Value::Range(self.range()), Value::Range(None))
        } else {
            let [date, _] = self.dates();
            (Value::Single(date), Value::Single(None))
        };
        if rules.allow(&typed) { typed } else { empty }
    }

    /// The rules of the fields, and what is wrong with a range as a whole.
    pub fn segments<'a>(&self, options: &Options<'_>) -> Segments<'a> {
        let rules = &options.rules;
        // The fields outlive the check of the app, so they only know the answer for
        // the dates in them.
        let taken = self.dates().into_iter().flatten();
        let taken: Vec<Date> = taken.filter(|date| (rules.unavailable)(*date)).collect();
        let mut segments = Segments::new(date_field::Rules {
            names: Some(Rc::new(options.names.clone())),
            min: rules.min.map(Into::into),
            max: rules.max.map(Into::into),
            unavailable: Some(Rc::new(move |date| taken.contains(&date))),
            ..date_field::Rules::new(rules.today)
        });
        segments.read_only = rules.status != Status::Enabled;
        if self.ranged {
            segments.whole = self.problem(rules);
        }
        segments
    }

    fn problem(&self, rules: &Rules<'_>) -> Option<(Problem, String)> {
        if let [Some(_), None] | [None, Some(_)] = self.dates() {
            return Some((Problem::Partial, String::new()));
        }
        let problem = rules.problem(&Value::Range(Some(self.range()?)))?;
        let days = match problem {
            Problem::TooShort => Some(rules.min_days),
            Problem::TooLong => rules.max_days,
            Problem::Partial
            | Problem::Unreadable
            | Problem::BeforeMin
            | Problem::AfterMax
            | Problem::Unavailable => None,
        };
        Some((
            problem,
            days.map_or_else(String::new, |days| days.to_string()),
        ))
    }
}
