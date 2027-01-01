// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use std::borrow::Cow;

use super::{Date, DateRange, Month, Period, Weekday};

pub type Text = Cow<'static, str>;

/// A part of a date or a time that people edit on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
    /// AM or PM.
    Period,
}

/// The words of one language. Start from [`ENGLISH`] and replace what differs.
///
/// `long`, `medium` and `heading` are texts with `{weekday}`, `{day}`, `{month}`
/// and `{year}` in them, in the order that the language writes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// January first.
    pub months: [Text; 12],
    pub months_short: [Text; 12],
    /// Sunday first.
    pub weekdays: [Text; 7],
    /// What heads the columns of a calendar.
    pub weekdays_short: [Text; 7],
    /// AM, then PM.
    pub periods: [Text; 2],
    /// Accessible names, in the order of [`Part`].
    pub parts: [Text; 7],
    /// What an empty part shows, in the order of [`Part`].
    pub placeholders: [Text; 7],
    /// A whole date with the long names, as assistive technology reads it.
    pub long: Text,
    /// A date with the short month name.
    pub medium: Text,
    /// A month above a calendar.
    pub heading: Text,
    /// Words that follow the date in a day's accessible name.
    pub today: Text,
    /// Only for a host that cannot expose the state.
    pub selected: Text,
    pub unavailable: Text,
    pub range_start: Text,
    pub range_end: Text,
    /// Accessible names of the buttons that turn the months.
    pub previous_month: Text,
    pub next_month: Text,
    /// The accessible name of a week, with `{number}` in it.
    pub week: Text,
    /// The accessible value of a part that holds nothing.
    pub empty: Text,
}

macro_rules! text {
    ($($text:literal),*) => { [$(Cow::Borrowed($text)),*] };
}

pub static ENGLISH: Names = Names {
    months: text![
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December"
    ],
    months_short: text![
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
    ],
    weekdays: text![
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday"
    ],
    weekdays_short: text!["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    periods: text!["AM", "PM"],
    parts: text![
        "year", "month", "day", "hour", "minute", "second", "AM or PM"
    ],
    placeholders: text!["yyyy", "mm", "dd", "--", "--", "--", "--"],
    long: Cow::Borrowed("{weekday}, {month} {day}, {year}"),
    medium: Cow::Borrowed("{month} {day}, {year}"),
    heading: Cow::Borrowed("{month} {year}"),
    today: Cow::Borrowed("today"),
    selected: Cow::Borrowed("selected"),
    unavailable: Cow::Borrowed("unavailable"),
    range_start: Cow::Borrowed("start of range"),
    range_end: Cow::Borrowed("end of range"),
    previous_month: Cow::Borrowed("Previous month"),
    next_month: Cow::Borrowed("Next month"),
    week: Cow::Borrowed("Week {number}"),
    empty: Cow::Borrowed("empty"),
};

impl Default for Names {
    fn default() -> Self {
        ENGLISH.clone()
    }
}

fn of_month(names: &[Text; 12], month: u8) -> &str {
    names
        .get(usize::from(month).wrapping_sub(1))
        .map_or("", |name| name)
}

impl Names {
    /// The long name of a month from 1 to 12.
    pub fn month(&self, month: u8) -> &str {
        of_month(&self.months, month)
    }

    /// The short name of a month from 1 to 12.
    pub fn month_short(&self, month: u8) -> &str {
        of_month(&self.months_short, month)
    }

    pub fn weekday(&self, weekday: Weekday) -> &str {
        &self.weekdays[weekday.index()]
    }

    pub fn weekday_short(&self, weekday: Weekday) -> &str {
        &self.weekdays_short[weekday.index()]
    }

    pub fn period(&self, period: Period) -> &str {
        &self.periods[period as usize]
    }

    pub fn part(&self, part: Part) -> &str {
        &self.parts[part as usize]
    }

    pub fn placeholder(&self, part: Part) -> &str {
        &self.placeholders[part as usize]
    }

    /// "Week 42" in English.
    pub fn week(&self, number: u8) -> String {
        self.week.replace("{number}", &number.to_string())
    }

    fn fill(&self, text: &str, date: Date, months: &[Text; 12]) -> String {
        text.replace("{weekday}", self.weekday(date.weekday()))
            .replace("{day}", &date.day().to_string())
            .replace("{year}", &date.year().to_string())
            .replace("{month}", of_month(months, date.month()))
    }

    /// "Friday, October 16, 2026" in English.
    pub fn long(&self, date: Date) -> String {
        self.fill(&self.long, date, &self.months)
    }

    /// "Oct 16, 2026" in English.
    pub fn medium(&self, date: Date) -> String {
        self.fill(&self.medium, date, &self.months_short)
    }

    /// Both ends of a range, or the one day it has.
    pub fn range(&self, range: DateRange) -> String {
        let start = self.medium(range.start());
        if range.start() == range.end() {
            return start;
        }
        format!("{start} \u{2013} {}", self.medium(range.end()))
    }

    /// The months from `first` to `last`, such as "October – November 2026".
    pub fn heading(&self, first: Month, last: Month) -> String {
        let one = |month: Month, name: &str| {
            let text = self.heading.replace("{year}", &month.year().to_string());
            text.replace("{month}", name)
        };
        let (start, end) = (self.month(first.number()), self.month(last.number()));
        if first == last {
            one(first, start)
        } else if first.year() == last.year() {
            one(first, &format!("{start} \u{2013} {end}"))
        } else {
            format!("{} \u{2013} {}", one(first, start), one(last, end))
        }
    }
}
