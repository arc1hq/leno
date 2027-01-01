// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use std::ops::{Index, IndexMut};

use super::{Format, Part, Value};
use crate::util::date::{Date, DateTime, Month, Period, Time};

/// A leap year, so that February 29 is possible before the year is known.
const LEAP: u16 = 2000;

/// Digits typed into a part that may take another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typing {
    pub part: Part,
    pub text: String,
}

/// What each part holds, in the order of [`Part`]. The hour is the one shown,
/// so 12 is midnight on a 12 hour clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts([Option<u16>; 7]);

impl Index<Part> for Parts {
    type Output = Option<u16>;

    fn index(&self, part: Part) -> &Option<u16> {
        &self.0[part as usize]
    }
}

impl IndexMut<Part> for Parts {
    fn index_mut(&mut self, part: Part) -> &mut Option<u16> {
        &mut self.0[part as usize]
    }
}

impl Parts {
    /// The parts that a format shows of a value.
    pub fn of(value: Option<Value>, format: &Format) -> Parts {
        let mut parts = Parts::default();
        if let Some(date) = value.and_then(Value::date) {
            parts[Part::Year] = Some(date.year());
            parts[Part::Month] = Some(date.month().into());
            parts[Part::Day] = Some(date.day().into());
        }
        if let Some(time) = value.and_then(Value::time) {
            let (hour, period) = time.hour12();
            let hour = if format.twelve() { hour } else { time.hour() };
            parts[Part::Hour] = Some(hour.into());
            parts[Part::Minute] = Some(time.minute().into());
            parts[Part::Second] = Some(time.second().into());
            parts[Part::Period] = Some(period as u16);
        }
        parts
    }

    /// The value, once every part of the format is filled.
    pub fn value(&self, format: &Format) -> Option<Value> {
        if format.parts().any(|part| self[part].is_none()) {
            return None;
        }
        let date = || Date::new(self[Part::Year]?, self[Part::Month]?, self[Part::Day]?);
        let time = || {
            let shown = |part| Some(if format.has(part) { self[part]? } else { 0 });
            let mut hour = self[Part::Hour]?;
            if format.twelve() {
                hour = hour % 12 + 12 * self[Part::Period]?;
            }
            Time::new(hour, shown(Part::Minute)?, shown(Part::Second)?)
        };
        Some(match (format.has(Part::Day), format.has(Part::Hour)) {
            (true, true) => Value::DateTime(DateTime {
                date: date()?,
                time: time()?,
            }),
            (true, false) => Value::Date(date()?),
            (false, _) => Value::Time(time()?),
        })
    }

    /// The smallest and largest number of a part. A day depends on its month.
    pub fn limits(&self, part: Part, format: &Format) -> (u16, u16) {
        match part {
            Part::Year => (1, 9999),
            Part::Month => (1, 12),
            Part::Day => (1, self.month_days()),
            Part::Hour if format.twelve() => (1, 12),
            Part::Hour => (0, 23),
            Part::Minute | Part::Second => (0, 59),
            Part::Period => (Period::Am as u16, Period::Pm as u16),
        }
    }

    fn month_days(&self) -> u16 {
        self[Part::Month]
            .and_then(|month| Month::new(self[Part::Year].unwrap_or(LEAP), month))
            .map_or(31, |month| month.days().into())
    }

    /// A day past the end of its month becomes the last one.
    pub fn clamp_day(&mut self) {
        let days = self.month_days();
        self[Part::Day] = self[Part::Day].map(|day| day.min(days));
    }
}

/// How far Page Up goes.
pub const fn page(part: Part) -> i32 {
    match part {
        Part::Year => 5,
        Part::Month | Part::Hour => 3,
        Part::Day => 7,
        Part::Minute | Part::Second => 15,
        Part::Period => 1,
    }
}

/// Where an empty part starts when a key steps it. A time has no such place.
pub fn today(part: Part, today: Date) -> Option<u16> {
    match part {
        Part::Year => Some(today.year()),
        Part::Month => Some(today.month().into()),
        Part::Day => Some(today.day().into()),
        Part::Hour | Part::Minute | Part::Second | Part::Period => None,
    }
}

/// Wraps at the limits and leaves the other parts alone.
pub fn step(value: Option<u16>, by: i32, (min, max): (u16, u16), start: u16) -> u16 {
    let Some(value) = value else {
        return start;
    };
    let (low, span) = (i32::from(min), i32::from(max - min) + 1);
    let next = low + (i32::from(value) - low + by).rem_euclid(span);
    u16::try_from(next).unwrap_or(min)
}
