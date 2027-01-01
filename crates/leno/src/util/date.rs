// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/date.md")]

mod names;
#[cfg(test)]
mod tests;
mod time;

use std::{error::Error, fmt, str::FromStr};

pub use names::{ENGLISH, Names, Part, Text};
pub use time::{DateTime, Period, Time};

/// Days from year 0 to January 1 1970, counted from March 1.
const EPOCH: i32 = 719_468;
/// Days in 400 years.
const ERA: i32 = 146_097;
const FIRST: i32 = -719_162;
const LAST: i32 = 2_932_896;

/// Text that is not an ISO date or time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotIso;

impl fmt::Display for NotIso {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an ISO date or time")
    }
}

impl Error for NotIso {}

/// The number in text of exactly `length` digits.
fn digits(text: &str, length: usize) -> Option<u16> {
    let plain = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weekday {
    Sunday,
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Sunday,
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
    ];

    /// 0 for Sunday to 6 for Saturday.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The seven days of a week that starts on this one.
    pub fn week(self) -> [Weekday; 7] {
        std::array::from_fn(|at| Self::ALL[(self.index() + at) % 7])
    }
}

/// A day in the Gregorian calendar, from year 1 to 9999. It has no time and no
/// time zone. Text is ISO 8601, such as `2026-10-16`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    pub const MIN: Date = Date {
        year: 1,
        month: 1,
        day: 1,
    };
    pub const MAX: Date = Date {
        year: 9999,
        month: 12,
        day: 31,
    };

    /// Nothing for a day that does not exist. Takes any integers, so the parts
    /// of another crate's date fit as they are.
    pub fn new(
        year: impl TryInto<u16>,
        month: impl TryInto<u8>,
        day: impl TryInto<u8>,
    ) -> Option<Date> {
        let month = Month::new(year, month)?;
        let day = day.try_into().ok()?;
        (1..=month.days()).contains(&day).then_some(Date {
            year: month.year,
            month: month.month,
            day,
        })
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    /// 1 for January to 12 for December.
    pub const fn month(self) -> u8 {
        self.month
    }

    pub const fn day(self) -> u8 {
        self.day
    }

    /// Days since January 1 1970, negative before it.
    pub fn days(self) -> i32 {
        let (year, month) = (i32::from(self.year), i32::from(self.month));
        // Years start in March here, so that a leap day comes last.
        let year = if month <= 2 { year - 1 } else { year };
        let (era, year) = (year / 400, year % 400);
        let day = (153 * ((month + 9) % 12) + 2) / 5 + i32::from(self.day) - 1;
        era * ERA + year * 365 + year / 4 - year / 100 + day - EPOCH
    }

    /// The day that [`days`](Self::days) counts to.
    pub fn from_days(days: i32) -> Option<Date> {
        if !(FIRST..=LAST).contains(&days) {
            return None;
        }
        let days = days + EPOCH;
        let (era, day) = (days / ERA, days % ERA);
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let shifted = (5 * day + 2) / 153;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year + era * 400 + i32::from(month <= 2);
        Date::new(year, month, day - (153 * shifted + 2) / 5 + 1)
    }

    /// Stops at [`MIN`](Self::MIN) and [`MAX`](Self::MAX), as all arithmetic here does.
    #[must_use]
    pub fn add_days(self, days: i32) -> Date {
        let end = if days < 0 { Self::MIN } else { Self::MAX };
        Date::from_days(self.days().saturating_add(days)).unwrap_or(end)
    }

    /// Keeps the day where it can. A month after January 31 is the last day of February.
    #[must_use]
    pub fn add_months(self, months: i32) -> Date {
        let end = if months < 0 { Self::MIN } else { Self::MAX };
        Month::of(self)
            .checked_add(months)
            .map_or(end, |month| month.at(self.day))
    }

    #[must_use]
    pub fn add_years(self, years: i32) -> Date {
        self.add_months(years.saturating_mul(12))
    }

    /// Positive when `other` is later.
    pub fn days_until(self, other: Date) -> i32 {
        other.days() - self.days()
    }

    pub fn weekday(self) -> Weekday {
        // January 1 1970 was a Thursday.
        let index = usize::try_from((self.days() + 4).rem_euclid(7)).unwrap_or(0);
        Weekday::ALL[index]
    }

    /// Days since the week began.
    fn into_week(self, first: Weekday) -> i32 {
        let into = (self.weekday().index() + 7 - first.index()) % 7;
        i32::try_from(into).unwrap_or(0)
    }

    #[must_use]
    pub fn start_of_week(self, first: Weekday) -> Date {
        self.add_days(-self.into_week(first))
    }

    #[must_use]
    pub fn end_of_week(self, first: Weekday) -> Date {
        self.add_days(6 - self.into_week(first))
    }

    /// The ISO 8601 number of its week, from 1 to 53. Such a week starts on Monday
    /// and belongs to the year that has its Thursday.
    pub fn iso_week(self) -> u8 {
        let thursday = self.start_of_week(Weekday::Monday).add_days(3);
        let first = Date {
            month: 1,
            day: 1,
            ..thursday
        };
        u8::try_from(first.days_until(thursday) / 7 + 1).unwrap_or(53)
    }

    /// The nearest day that is not before `min` or after `max`.
    #[must_use]
    pub fn within(self, min: Option<Date>, max: Option<Date>) -> Date {
        let capped = max.map_or(self, |max| self.min(max));
        min.map_or(capped, |min| capped.max(min))
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Debug for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Date {
    type Err = NotIso;

    fn from_str(text: &str) -> Result<Date, NotIso> {
        let mut parts = text.split('-');
        let mut next = |length| parts.next().and_then(|part| digits(part, length));
        let (year, month, day) = (next(4), next(2), next(2));
        let date = Date::new(
            year.ok_or(NotIso)?,
            month.ok_or(NotIso)?,
            day.ok_or(NotIso)?,
        );
        date.filter(|_| parts.next().is_none()).ok_or(NotIso)
    }
}

/// How many weeks [`Month::grid`] gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weeks {
    /// Four to six, as many as the month touches.
    #[default]
    Needed,
    /// Always six, so that a calendar keeps its height.
    Six,
}

/// A month of a year, from January of year 1 to December 9999.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    year: u16,
    month: u8,
}

impl Month {
    pub const MIN: Month = Month { year: 1, month: 1 };
    pub const MAX: Month = Month {
        year: 9999,
        month: 12,
    };

    pub fn new(year: impl TryInto<u16>, month: impl TryInto<u8>) -> Option<Month> {
        let (year, month) = (year.try_into().ok()?, month.try_into().ok()?);
        let real = (1..=9999).contains(&year) && (1..=12).contains(&month);
        real.then_some(Month { year, month })
    }

    pub const fn of(date: Date) -> Month {
        Month {
            year: date.year,
            month: date.month,
        }
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    /// 1 for January to 12 for December.
    pub const fn number(self) -> u8 {
        self.month
    }

    pub const fn days(self) -> u8 {
        let leap = self.year.is_multiple_of(4)
            && (!self.year.is_multiple_of(100) || self.year.is_multiple_of(400));
        match self.month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    pub const fn first(self) -> Date {
        Date {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }

    pub const fn last(self) -> Date {
        Date {
            year: self.year,
            month: self.month,
            day: self.days(),
        }
    }

    /// A day of this month. One past its end becomes the last day.
    pub fn at(self, day: u8) -> Date {
        Date {
            day: day.clamp(1, self.days()),
            ..self.first()
        }
    }

    pub fn contains(self, date: Date) -> bool {
        Month::of(date) == self
    }

    fn index(self) -> i32 {
        i32::from(self.year) * 12 + i32::from(self.month) - 1
    }

    /// Nothing before [`MIN`](Self::MIN) or after [`MAX`](Self::MAX).
    pub fn checked_add(self, months: i32) -> Option<Month> {
        let index = self.index().checked_add(months)?;
        Month::new(index.div_euclid(12), index.rem_euclid(12) + 1)
    }

    /// Stops at [`MIN`](Self::MIN) and [`MAX`](Self::MAX).
    #[must_use]
    pub fn add_months(self, months: i32) -> Month {
        let end = if months < 0 { Self::MIN } else { Self::MAX };
        self.checked_add(months).unwrap_or(end)
    }

    /// Positive when `other` is later.
    pub fn months_until(self, other: Month) -> i32 {
        other.index() - self.index()
    }

    /// Weeks that start on `first` and cover the month, with the days around it.
    /// A place is empty only before year 1 and after year 9999.
    pub fn grid(self, first: Weekday, weeks: Weeks) -> Vec<[Option<Date>; 7]> {
        let before = self.first().into_week(first);
        let start = self.first().days() - before;
        let count = match weeks {
            Weeks::Needed => (before + i32::from(self.days()) + 6) / 7,
            Weeks::Six => 6,
        };
        let mut days = (start..).map(Date::from_days);
        (0..count)
            .map(|_| std::array::from_fn(|_| days.next().flatten()))
            .collect()
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl fmt::Debug for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Every day from a start to an end, with both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateRange {
    start: Date,
    end: Date,
}

impl DateRange {
    /// The earlier day becomes the start.
    pub fn new(a: Date, b: Date) -> DateRange {
        DateRange {
            start: a.min(b),
            end: a.max(b),
        }
    }

    pub const fn start(self) -> Date {
        self.start
    }

    pub const fn end(self) -> Date {
        self.end
    }

    /// How many days it has. A day to itself is 1.
    pub fn days(self) -> i32 {
        self.start.days_until(self.end) + 1
    }

    pub fn contains(self, date: Date) -> bool {
        (self.start..=self.end).contains(&date)
    }

    pub fn iter(self) -> impl DoubleEndedIterator<Item = Date> {
        (self.start.days()..=self.end.days()).filter_map(Date::from_days)
    }
}
