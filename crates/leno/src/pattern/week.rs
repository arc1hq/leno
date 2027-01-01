#![doc = include_str!("../../docs/week.md")]

#[cfg(test)]
mod tests;

use crate::behavior::spans::{self, Action, Axis, Options, Span, board::Sheet};

const DAY: u16 = 1440;
const LENGTH: f64 = 1440.0;

/// The tracks that a [`Week`] puts its events on.
pub const HOURS: &str = "hours";
pub const DAYS: &str = "days";

/// A day, and the minutes since its midnight. Days are plain numbers in order,
/// such as the days since 1970 that every date library can give.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment {
    pub day: i32,
    pub minute: u16,
}

impl Moment {
    pub const fn new(day: i32, minute: u16) -> Self {
        Self { day, minute }
    }

    fn minutes(self) -> i64 {
        i64::from(self.day) * i64::from(DAY) + i64::from(self.minute)
    }

    fn from_minutes(minutes: i64) -> Self {
        let day = i64::from(DAY);
        let minute = u16::try_from(minutes.rem_euclid(day)).unwrap_or_default();
        let limit = if minutes < 0 { i32::MIN } else { i32::MAX };
        let day = i32::try_from(minutes.div_euclid(day)).unwrap_or(limit);
        Self { day, minute }
    }
}

/// When an event takes place. A whole-day event runs from midnight to the
/// midnight after its last day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slot {
    pub start: Moment,
    pub end: Moment,
    pub all_day: bool,
}

impl Slot {
    pub const fn new(start: Moment, end: Moment) -> Self {
        Self {
            start,
            end,
            all_day: false,
        }
    }

    /// Whole days, from the first to the last one.
    pub const fn days(first: i32, last: i32) -> Self {
        Self {
            start: Moment::new(first, 0),
            end: Moment::new(last.saturating_add(1), 0),
            all_day: true,
        }
    }
}

/// What people ask the app to do with its events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Add(Slot),
    /// Give the event with this key a new time, or a new length.
    Move(String, Slot),
    Remove(String),
}

/// The days of a view, which can leave some out, such as the weekend.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Week {
    days: Vec<i32>,
}

impl Week {
    pub fn new(days: impl IntoIterator<Item = i32>) -> Self {
        let mut days: Vec<_> = days.into_iter().collect();
        days.sort_unstable();
        days.dedup();
        Self { days }
    }

    pub fn days(&self) -> &[i32] {
        &self.days
    }

    fn count(&self) -> u16 {
        u16::try_from(self.days.len()).unwrap_or(u16::MAX)
    }

    /// The hours of every day as one track that is folded into columns. `click`
    /// is the length of an event that a click adds, and both are in minutes.
    pub fn hours(&self, step: u16, click: u16) -> Sheet {
        let options = Options {
            max: f64::from(self.count()) * LENGTH,
            step: f64::from(step.max(1)),
            click_size: Some(f64::from(click.max(step).max(1))),
            fold: self.count().max(1),
            overhang: true,
            ..Options::default()
        };
        Sheet {
            shares: true,
            ..Sheet::new(options, HOURS)
        }
    }

    /// The row of whole days.
    pub fn whole_days(&self) -> Sheet {
        let options = Options {
            axis: Axis::Horizontal,
            max: f64::from(self.count()),
            click_size: Some(1.0),
            overhang: true,
            ..Options::default()
        };
        Sheet {
            shares: true,
            ..Sheet::new(options, DAYS)
        }
    }

    /// Where a moment lies in the view, in minutes from its left edge. A day
    /// that is left out takes no room.
    fn offset(&self, at: i64) -> Option<f64> {
        let (first, last) = (*self.days.first()?, *self.days.last()?);
        let day = at.div_euclid(i64::from(DAY));
        let from = |day: i32| minutes(at - i64::from(day) * i64::from(DAY));
        if day < i64::from(first) {
            return Some(from(first));
        }
        let index = self.days.iter().take_while(|d| i64::from(**d) < day);
        let index = u32::try_from(index.count()).unwrap_or_default();
        if day > i64::from(last) {
            return Some(f64::from(index - 1) * LENGTH + from(last));
        }
        let shown = self.days.iter().find(|d| i64::from(**d) >= day)?;
        Some(f64::from(index).mul_add(LENGTH, from(*shown).max(0.0)))
    }

    /// The moment at a place in the view. `end` takes a midnight as the end of
    /// the day before it rather than the start of the day after.
    fn moment(&self, at: f64, end: bool) -> Option<i64> {
        let (first, last) = (*self.days.first()?, *self.days.last()?);
        let midnight = |day: i32| i64::from(day) * i64::from(DAY);
        if at < 0.0 {
            return Some(midnight(first) + whole(at));
        }
        let mut start = 0.0;
        for day in &self.days {
            let past = start + LENGTH;
            if at < past || (end && at <= past) || day == &last {
                return Some(midnight(*day) + whole(at - start));
            }
            start = past;
        }
        None
    }

    /// The span that draws an event, or `None` when none of it is in view.
    pub fn span(&self, key: &str, slot: &Slot, locked: bool) -> Option<Span> {
        let (start, end) = (
            slot.start.minutes(),
            slot.end.minutes().max(slot.start.minutes()),
        );
        let from = self.offset(start)?;
        // The last minute decides the day, so that midnight ends the day before.
        let to = if end > start {
            self.offset(end - 1)? + 1.0
        } else {
            from
        };
        let limit = f64::from(self.count()) * LENGTH;
        let hidden = end > start
            && self.days.iter().all(|day| {
                let midnight = i64::from(*day) * i64::from(DAY);
                end <= midnight || start >= midnight + i64::from(DAY)
            });
        if hidden || to < 0.0 || from >= limit || (to <= 0.0 && end > start) {
            return None;
        }
        let mut span = if slot.all_day {
            let (from, to) = ((from / LENGTH).floor(), (to / LENGTH).ceil());
            Span::new(key, DAYS, from, to.max(from + 1.0))
        } else {
            Span::new(key, HOURS, from, to)
        };
        span.disabled = locked;
        Some(span)
    }

    /// The time of a span that people drag. `before` is the event as the app
    /// has it, which keeps the parts of it that the view leaves out. It has no
    /// say once the event went from the hours to the whole days or back.
    pub fn slot(&self, span: &Span, before: Option<&Slot>) -> Slot {
        let all_day = span.track == DAYS;
        let scale = if all_day { LENGTH } else { 1.0 };
        let (from, to) = (span.start * scale, span.end * scale);
        let at = |at, end| self.moment(at, end).unwrap_or_default();
        // Hours and whole days do not measure each other.
        let before = before.filter(|slot| slot.all_day == all_day);
        let old = before.and_then(|slot| Some((slot, self.span("", slot, false)?)));
        let (start, end) = if let Some((slot, old)) = old {
            let (first, last) = (old.start * scale, old.end * scale);
            let (start, end) = (slot.start.minutes(), slot.end.minutes());
            let longer = (to - from) - (last - first);
            if same(first, from) {
                (start, if same(longer, 0.0) { end } else { at(to, true) })
            } else if same(last, to) {
                (at(from, false), end)
            } else {
                let moved = at(from, false);
                (moved, moved + end - start + whole(longer))
            }
        } else {
            (at(from, false), at(to, true))
        };
        Slot {
            start: Moment::from_minutes(start),
            end: Moment::from_minutes(end.max(start)),
            all_day,
        }
    }

    /// What a change of the board asks of the app.
    pub fn change(&self, change: &spans::Change, before: Option<&Slot>) -> Change {
        let key = || change.span.id.clone();
        match change.action {
            Action::Draw => Change::Add(self.slot(&change.span, None)),
            Action::Move | Action::Resize => Change::Move(key(), self.slot(&change.span, before)),
            Action::Delete => Change::Remove(key()),
        }
    }
}

/// Say when an event takes place, in English. `day` names a day and can leave
/// out those it does not know. `time` writes the minutes since midnight.
pub fn describe(
    slot: &Slot,
    day: impl Fn(i32) -> Option<String>,
    time: impl Fn(u16) -> String,
) -> String {
    // Midnight belongs to the day before it.
    let last = Moment::from_minutes(slot.end.minutes().max(slot.start.minutes() + 1) - 1).day;
    let first = day(slot.start.day);
    let second = day(last).filter(|_| last != slot.start.day);
    if slot.all_day {
        let days = match (first, second) {
            (Some(first), Some(second)) => format!("{first} to {second}, "),
            (Some(only), None) | (None, Some(only)) => format!("{only}, "),
            (None, None) => String::new(),
        };
        return format!("{days}all day");
    }
    let place = |day: Option<String>, minute| match day {
        Some(day) => format!("{day} {}", time(minute)),
        None => time(minute),
    };
    let start = place(first, slot.start.minute);
    let end = place(second, slot.end.minute);
    format!("{start} to {end}")
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.5
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a view is far shorter than i64 can count, and a float cast saturates"
)]
fn whole(minutes: f64) -> i64 {
    minutes.round() as i64
}

#[expect(
    clippy::cast_precision_loss,
    reason = "centuries of minutes are still exact"
)]
fn minutes(count: i64) -> f64 {
    count as f64
}
