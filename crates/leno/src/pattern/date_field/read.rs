// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::format::{MARKS, digit, shown};
use super::parts::Parts;
use super::{Format, Part, Token, Value};
use crate::util::date::{Date, DateTime, Names, Time};
use crate::util::fuzzy::fold;

/// A year with two digits is at most this far ahead of today.
const AHEAD: u16 = 20;

/// The year that two digits mean, from 79 years ago to 20 years ahead.
pub fn full_year(year: u16, today: Date) -> u16 {
    let last = today.year() + AHEAD;
    let full = last / 100 * 100 + year;
    if full > last {
        // The first century has no earlier one.
        full.checked_sub(100)
            .filter(|year| *year > 0)
            .unwrap_or(year)
    } else {
        full
    }
}

#[derive(Clone, Debug)]
enum Word {
    /// Digits, and whether a colon ties them to the digits before.
    Number(String, bool),
    Letters(String),
}

/// Digits and letters in order, without what is between them.
fn words(text: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut before = ' ';
    for c in text.chars() {
        let joins = before.is_alphanumeric();
        match words.last_mut() {
            Some(Word::Number(number, _)) if joins && c.is_ascii_digit() => number.push(c),
            Some(Word::Letters(letters)) if joins && c.is_alphabetic() => letters.push(c),
            _ if c.is_ascii_digit() => words.push(Word::Number(c.to_string(), before == ':')),
            _ if c.is_alphabetic() => words.push(Word::Letters(c.to_string())),
            _ => {}
        }
        before = c;
    }
    words
}

/// Take a name out of the text where it stands as a word of its own.
fn take(text: &mut String, name: &str) -> bool {
    let (Some(first), Some(last)) = (name.chars().next(), name.chars().next_back()) else {
        return false;
    };
    // Digits may touch letters, as in "7pm".
    let parted = |c: Option<char>, edge: char| {
        c.is_none_or(|c| {
            !(c.is_alphabetic() && edge.is_alphabetic()
                || c.is_ascii_digit() && edge.is_ascii_digit())
        })
    };
    let found = text.match_indices(name).map(|(at, _)| at).find(|at| {
        let (head, tail) = (&text[..*at], &text[at + name.len()..]);
        parted(head.chars().next_back(), first) && parted(tail.chars().next(), last)
    });
    if let Some(at) = found {
        text.replace_range(at..at + name.len(), " ");
    }
    found.is_some()
}

/// A name as typed text is matched, without a closing mark as in "Okt.".
fn plain(name: &str) -> String {
    fold(name.trim_end_matches(|c: char| !c.is_alphanumeric()))
}

fn months(names: &Names) -> Vec<(String, u8)> {
    let long = names.months.iter().zip(1..);
    let short = names.months_short.iter().zip(1..);
    long.chain(short)
        .map(|(name, month)| (plain(name), month))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// The month a word names, in full or by three letters that no other starts with.
fn month_named(word: &str, months: &[(String, u8)]) -> Option<u8> {
    let exact = months.iter().find(|(name, _)| name == word);
    if let Some((_, month)) = exact {
        return Some(*month);
    }
    if word.chars().count() < 3 {
        return None;
    }
    let mut found = months.iter().filter(|(name, _)| name.starts_with(word));
    let (_, month) = found.next()?;
    found.all(|(_, other)| other == month).then_some(*month)
}

/// Names of several words or with digits, such as "tháng 10".
fn take_month(text: &mut String, months: &[(String, u8)]) -> Option<u8> {
    let mut spaced: Vec<_> = months
        .iter()
        .filter(|(name, _)| name.chars().any(|c| !c.is_alphabetic()))
        .collect();
    spaced.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    let found = spaced.into_iter().find(|(name, _)| take(text, name));
    found.map(|(_, month)| *month)
}

fn take_period(text: &mut String, names: &Names) -> Option<u16> {
    let mut periods: Vec<(String, u16)> = Vec::new();
    for (name, period) in names.periods.iter().zip(0..) {
        periods.push((fold(name), period));
    }
    for (name, period) in [("am", 0), ("pm", 1), ("a.m.", 0), ("p.m.", 1)] {
        periods.push((name.to_owned(), period));
    }
    // The longest first, so that "m" does not take the end of another name.
    periods.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    let found = periods.into_iter().find(|(name, _)| take(text, name));
    found.map(|(_, period)| period)
}

/// What may stand between the two dates of a range. Some also stand within one.
fn splits(c: char) -> bool {
    c.is_whitespace() || "/-~\u{2013}\u{2014}\u{2212}\u{301c}\u{ff5e}".contains(c)
}

fn iso(text: &str) -> Option<Value> {
    let date = || text.parse().map(Value::Date).ok();
    let time = || text.parse().map(Value::Time).ok();
    let both = || text.parse().map(Value::DateTime).ok();
    date().or_else(time).or_else(both)
}

impl Format {
    /// The value in text that someone typed or copied elsewhere.
    ///
    /// Besides ISO 8601 it takes the parts in the order of this format with any
    /// separators, digits alone, a month by name and a year of two digits. A
    /// missing year is today's.
    pub fn read(&self, text: &str, names: &Names, today: Date) -> Option<Value> {
        let text: String = text
            .trim()
            .chars()
            .filter(|c| !MARKS.contains(c))
            .map(|c| digit(c).unwrap_or(c))
            .collect();
        if let Some(value) = iso(&text) {
            return self.fit(value);
        }
        let mut text = fold(&text);
        let period = self
            .has(Part::Hour)
            .then(|| take_period(&mut text, names))
            .flatten();
        let months = months(names);
        let mut month = take_month(&mut text, &months);
        let mut numbers = Vec::new();
        for word in words(&text) {
            match word {
                Word::Number(number, tied) => numbers.push((number, tied)),
                Word::Letters(word) => {
                    let found = month_named(&word, &months);
                    if month.is_none() && found.is_some() {
                        month = found;
                    } else if !self.expects(&word, names) {
                        return None;
                    }
                }
            }
        }
        let (dates, times) = self.split(&numbers, month.is_some());
        let time = if times.is_empty() && period.is_none() {
            None
        } else {
            Some(read_time(times, period)?)
        };
        // A field with only a time leaves out the date beside it.
        let date = if !self.has(Part::Day) || dates.is_empty() && month.is_none() {
            None
        } else {
            Some(self.read_date(&dates, month, today)?)
        };
        let value = match (date, time) {
            (Some(date), Some(time)) => Value::DateTime(DateTime { date, time }),
            (Some(date), None) => Value::Date(date),
            (None, Some(time)) => Value::Time(time),
            (None, None) => return None,
        };
        self.fit(value)
    }

    /// The start and end in text that someone copied as a range, in the order of
    /// the text. Nothing for text that [`read`](Self::read) takes as one value.
    ///
    /// The two may have anything between them that is not part of either: a dash, a
    /// slash, a tab or a word such as "to". A year on only one of them holds for
    /// both, as in "Oct 16 \u{2013} Oct 20, 2026".
    pub fn read_range(&self, text: &str, names: &Names, today: Date) -> Option<(Value, Value)> {
        if self.read(text, names, today).is_some() {
            return None;
        }
        // A dash on its own, a tab and a line end part whole dates, so they go first.
        // Otherwise "Dec 28, 2030 - Jan 3" could end in 2030.
        let parted = |at: usize, split: &str| {
            let open = |c: Option<char>| c.is_some_and(char::is_whitespace);
            let between = open(text[..at].chars().next_back())
                && open(text[at + split.len()..].chars().next());
            if split.trim().is_empty() {
                split != " "
            } else {
                between
            }
        };
        let (whole, rest): (Vec<_>, Vec<_>) = text
            .match_indices(splits)
            .partition(|(at, split)| parted(*at, split));
        whole.into_iter().chain(rest).find_map(|(at, split)| {
            let (head, tail) = (&text[..at], text[at + split.len()..].trim_start());
            self.read(head, names, today)?;
            let word = tail.split_once(char::is_whitespace);
            let after = word.filter(|(word, _)| word.chars().all(char::is_alphabetic));
            [Some(tail), after.map(|(_, after)| after)]
                .into_iter()
                .flatten()
                .find_map(|tail| self.read_ends(head, tail, names, today))
        })
    }

    fn read_ends(
        &self,
        head: &str,
        tail: &str,
        names: &Names,
        today: Date,
    ) -> Option<(Value, Value)> {
        let ends = (
            self.read(head, names, today)?,
            self.read(tail, names, today)?,
        );
        let (Some(start), Some(end)) = (ends.0.date(), ends.1.date()) else {
            return Some(ends);
        };
        // Without a year of its own, a date moves along with today.
        let moves = |text: &str, date: Date| {
            let later = self.read(text, names, today.add_years(1));
            later.and_then(Value::date).map(Date::year) == Some(date.year() + 1)
        };
        let near = |text: &str, by: Date, years: i32| {
            let value = self.read(text, names, by)?;
            let past = match years {
                ..0 => value.date() > Some(by),
                _ => value.date() < Some(by),
            };
            if past {
                self.read(text, names, by.add_years(years))
            } else {
                Some(value)
            }
        };
        Some(match (moves(head, start), moves(tail, end)) {
            (true, false) => (near(head, end, -1)?, ends.1),
            (_, true) => (ends.0, near(tail, start, 1)?),
            (false, false) => ends,
        })
    }

    /// Text in this format, as the field shows it.
    pub fn write(&self, value: Value, names: &Names) -> Option<String> {
        let parts = Parts::of(Some(self.fit(value)?), self);
        let text = |token: &Token| match token {
            Token::Text(text) => Some(text.clone()),
            Token::Part { part, padded } => Some(shown(*part, parts[*part]?, *padded, names)),
        };
        self.tokens().iter().map(text).collect()
    }

    /// Whether a date may have this word: a weekday, or one that the language
    /// writes between the numbers, as in "16 de octubre".
    fn expects(&self, word: &str, names: &Names) -> bool {
        let within = |text: &str| {
            words(&fold(text))
                .iter()
                .any(|other| matches!(other, Word::Letters(letters) if letters == word))
        };
        let weekday = |name: &str| {
            within(name) || (word.chars().count() >= 2 && fold(name).starts_with(word))
        };
        let between = |token: &Token| match token {
            Token::Text(text) => within(text),
            Token::Part { .. } => false,
        };
        let mut long = names.long.to_string();
        for field in ["{weekday}", "{day}", "{month}", "{year}"] {
            long = long.replace(field, " ");
        }
        names.weekdays.iter().any(|name| weekday(name))
            || names.weekdays_short.iter().any(|name| within(name))
            || self.tokens().iter().any(between)
            || within(&long)
    }

    /// Tell the numbers of a date from those of a time. A colon marks a time.
    /// Without one, the count and the order of the format decide.
    fn split<'a>(
        &self,
        numbers: &'a [(String, bool)],
        named: bool,
    ) -> (Vec<&'a str>, Vec<&'a str>) {
        let all: Vec<&str> = numbers.iter().map(|(number, _)| number.as_str()).collect();
        if let Some(second) = numbers.iter().position(|(_, tied)| *tied) {
            let start = second.saturating_sub(1);
            let tied = numbers[second..].iter().take_while(|(_, tied)| *tied);
            let end = second + tied.count();
            let dates = all[..start].iter().chain(&all[end..]).copied().collect();
            return (dates, all[start..end].to_vec());
        }
        let count = if named { 2 } else { 3 };
        match (self.has(Part::Day), self.has(Part::Hour)) {
            (false, _) => (vec![], all),
            (true, true) if all.len() > count => {
                if self.first() == Part::Hour || self.first() == Part::Period {
                    let (times, dates) = all.split_at(all.len() - count);
                    (dates.to_vec(), times.to_vec())
                } else {
                    let (dates, times) = all.split_at(count);
                    (dates.to_vec(), times.to_vec())
                }
            }
            (true, _) => (all, vec![]),
        }
    }

    fn read_date(&self, numbers: &[&str], month: Option<u8>, today: Date) -> Option<Date> {
        let order: Vec<Part> = self
            .parts()
            .filter(|part| matches!(part, Part::Year | Part::Month | Part::Day))
            .collect();
        let date = |order: &[Part], numbers: &[&str]| {
            let number = |part: Part| {
                let at = order.iter().position(|other| *other == part)?;
                numbers.get(at).copied()
            };
            let year = match number(Part::Year) {
                Some(text) if text.len() <= 2 => full_year(text.parse().ok()?, today),
                Some(text) => text.parse().ok()?,
                None => today.year(),
            };
            let month = month.or_else(|| number(Part::Month)?.parse().ok())?;
            Date::new(year, month, number(Part::Day)?.parse::<u8>().ok()?)
        };
        let without = |part: Part| -> Vec<Part> {
            order
                .iter()
                .copied()
                .filter(|other| *other != part)
                .collect()
        };
        match (month, numbers) {
            (Some(_), [_]) => date(&[Part::Day], numbers),
            (Some(_), [first, second]) => {
                let order = without(Part::Month);
                // Languages may write a named month in another order than a number.
                date(&order, numbers).or_else(|| date(&order, &[second, first]))
            }
            (None, [digits]) => {
                let year = digits.len().checked_sub(4)?;
                if !matches!(year, 2 | 4) {
                    return None;
                }
                let mut rest = *digits;
                let split = order.iter().map(|part| {
                    let length = if *part == Part::Year { year } else { 2 };
                    let (number, after) = rest.split_at(length);
                    rest = after;
                    number
                });
                let numbers: Vec<&str> = split.collect();
                date(&order, &numbers)
            }
            (None, [_, _]) => date(&without(Part::Year), numbers),
            (None, [year, _, _]) if year.len() == 4 => {
                date(&[Part::Year, Part::Month, Part::Day], numbers)
            }
            (None, [_, _, _]) => date(&order, numbers),
            _ => None,
        }
    }
}

fn read_time(numbers: Vec<&str>, period: Option<u16>) -> Option<Time> {
    let mut read = numbers.into_iter().map(|number| number.parse::<u16>().ok());
    let mut hour = read.next()??;
    // An hour alone is only a time with its half of the day.
    let minute = match read.next() {
        Some(minute) => minute?,
        None => period.map(|_| 0)?,
    };
    let second = read.next().unwrap_or(Some(0))?;
    if read.next().is_some() {
        return None;
    }
    if let Some(period) = period {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + 12 * period;
    }
    Time::new(hour, minute, second)
}
