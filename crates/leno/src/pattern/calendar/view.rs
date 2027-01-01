// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Calendar, Outcome, Rules, Value};
use crate::Status;
use crate::behavior::grid::Way;
use crate::util::date::{Date, DateRange, Month, Names, Weekday};

/// Years before and after the shown one when `min` or `max` is missing.
const YEARS: u16 = 10;

/// Whether a day can be picked, and why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Open,
    /// The app said so. The day still takes focus.
    Unavailable,
    /// Picking it would break the range rules or the limit. It still takes focus.
    Refused,
    /// Before `min` or after `max`. It takes no focus.
    OutOfBounds,
    /// The whole calendar is off.
    Disabled,
}

/// How a day belongs to the selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// On its own, which includes a range of one day.
    Selected,
    Start,
    Middle,
    End,
}

/// One day to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub date: Date,
    /// It belongs to the month before or after. It takes presses but no focus.
    pub outside: bool,
    pub today: bool,
    pub mark: Mark,
    pub access: Access,
    /// The one day that Tab reaches, and that holds keyboard focus.
    pub stop: bool,
}

impl Day {
    pub fn selected(&self) -> bool {
        self.mark != Mark::None
    }

    pub fn disabled(&self) -> bool {
        self.access != Access::Open
    }

    /// The accessible name: the whole date, then what assistive technology
    /// could not tell otherwise. Expose [`selected`](Self::selected) and
    /// [`disabled`](Self::disabled) as states.
    pub fn label(&self, names: &Names) -> String {
        let mut label = names.long(self.date);
        let mut add = |word: &str| {
            label.push_str(", ");
            label.push_str(word);
        };
        if self.today {
            add(&names.today);
        }
        match self.mark {
            Mark::Start => add(&names.range_start),
            Mark::End => add(&names.range_end),
            Mark::None | Mark::Selected | Mark::Middle => {}
        }
        if self.access == Access::Unavailable {
            add(&names.unavailable);
        }
        label
    }
}

/// The ISO 8601 number of a week from [`Calendar::weeks`], which is the one of its
/// Thursday on whichever day it starts. Nothing for a week with no days to draw.
pub fn week_number(week: &[Option<Day>; 7]) -> Option<u8> {
    let (at, day) = (0..).zip(week).find_map(|(at, day)| Some((at, (*day)?)))?;
    let start = day.date.days() - at;
    (start..start + 7)
        .filter_map(Date::from_days)
        .find(|date| date.weekday() == Weekday::Thursday)
        .map(Date::iso_week)
}

/// A month or a year to choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthOption {
    /// Send it with [`Input::Show`](super::Input::Show) and the same place.
    pub month: Month,
    pub current: bool,
    pub enabled: bool,
}

impl Calendar {
    /// The months side by side.
    pub fn shown(&self, rules: &Rules<'_>) -> Vec<Month> {
        (0..i32::from(rules.months.max(1)))
            .filter_map(|at| self.month.checked_add(at))
            .collect()
    }

    fn visible(&self, rules: &Rules<'_>) -> DateRange {
        let last = self.month.add_months(i32::from(rules.months.max(1)) - 1);
        DateRange::new(self.month.first(), last.last())
    }

    pub(super) fn shows(&self, date: Date, rules: &Rules<'_>) -> bool {
        self.visible(rules).contains(date)
    }

    /// The day that Tab reaches: the focused one, or else the selection, today
    /// or the first day that can be picked. Nothing if no day can take focus.
    pub fn stop(&self, rules: &Rules<'_>) -> Option<Date> {
        if rules.status == Status::Disabled {
            return None;
        }
        let visible = self.visible(rules);
        let lands = |date: &Date| visible.contains(*date) && rules.in_bounds(*date);
        let open = |date: &Date| lands(date) && rules.open(*date);
        self.focused
            .filter(lands)
            .or_else(|| self.start.filter(lands))
            .or_else(|| self.value.dates().into_iter().find(open))
            .or_else(|| Some(rules.today).filter(open))
            .or_else(|| visible.iter().find(open))
            .or_else(|| visible.iter().find(lands))
    }

    /// The range to draw: the one being picked, up to the day under the pointer
    /// or with focus, or else the selected one.
    pub fn range(&self, rules: &Rules<'_>) -> Option<DateRange> {
        let Value::Range(held) = self.value else {
            return None;
        };
        let Some(start) = self.start else {
            return held;
        };
        let end = self.hover.or(self.focused).unwrap_or(start);
        let preview = DateRange::new(start, end);
        Some(if rules.spans(preview) {
            preview
        } else {
            DateRange::new(start, start)
        })
    }

    /// The weeks of one of the [`shown`](Self::shown) months. An empty place
    /// keeps its room but has nothing to draw. Days outside the month show only
    /// before the first month and after the last, so no day shows twice.
    pub fn weeks(&self, month: Month, rules: &Rules<'_>) -> Vec<[Option<Day>; 7]> {
        let range = self.range(rules);
        let stop = self.stop(rules);
        let reach = self.start.map(|start| self.reach(start, rules));
        let full = match &self.value {
            Value::Multiple(dates) => rules.limit.is_some_and(|limit| dates.len() >= limit),
            Value::Single(_) | Value::Range(_) => false,
        };
        let visible = self.visible(rules);
        let day = |date: Date| {
            let outside = !month.contains(date);
            if outside && (!rules.outside_days || visible.contains(date)) {
                return None;
            }
            let mark = self.mark(date, range);
            let refused = match (self.start, reach) {
                (Some(start), Some(reach)) => {
                    date != start
                        && !(reach.contains(date) && rules.fits(DateRange::new(start, date)))
                }
                _ => full && mark == Mark::None,
            };
            let access = if rules.status == Status::Disabled {
                Access::Disabled
            } else if !rules.in_bounds(date) {
                Access::OutOfBounds
            } else if (rules.unavailable)(date) {
                Access::Unavailable
            } else if refused {
                Access::Refused
            } else {
                Access::Open
            };
            Some(Day {
                date,
                outside,
                today: date == rules.today,
                mark,
                access,
                stop: !outside && stop == Some(date),
            })
        };
        let grid = month.grid(rules.first_weekday, rules.weeks);
        grid.into_iter()
            .map(|week| week.map(|date| date.and_then(day)))
            .collect()
    }

    fn mark(&self, date: Date, range: Option<DateRange>) -> Mark {
        let alone = match &self.value {
            Value::Single(held) => *held == Some(date),
            Value::Multiple(dates) => dates.binary_search(&date).is_ok(),
            Value::Range(_) => false,
        };
        match range.filter(|range| range.contains(date)) {
            None if alone => Mark::Selected,
            None => Mark::None,
            Some(range) if range.start() == range.end() => Mark::Selected,
            Some(range) if range.start() == date => Mark::Start,
            Some(range) if range.end() == date => Mark::End,
            Some(_) => Mark::Middle,
        }
    }

    /// The days on show that a range from `start` gets to before an unavailable
    /// one. Worked out once, as every day asks.
    fn reach(&self, start: Date, rules: &Rules<'_>) -> DateRange {
        let visible = self.visible(rules);
        // A week more covers the days around the months.
        let first = visible.start().add_days(-7).min(start);
        let last = visible.end().add_days(14).max(start);
        if rules.across_unavailable {
            return DateRange::new(first, last);
        }
        let taken = |date: &Date| (rules.unavailable)(*date);
        let before = DateRange::new(first, start).iter().rev().find(taken);
        let after = DateRange::new(start, last).iter().find(taken);
        DateRange::new(
            before.map_or(first, |date| date.add_days(1)).min(start),
            after.map_or(last, |date| date.add_days(-1)).max(start),
        )
    }

    /// Whether the previous or next button does anything.
    pub fn can_turn(&self, way: Way, rules: &Rules<'_>) -> bool {
        let months = self.visible(rules);
        rules.status != Status::Disabled
            && match way {
                Way::Back => months.start() > rules.min.unwrap_or(Date::MIN),
                Way::Ahead => months.end() < rules.max.unwrap_or(Date::MAX),
            }
    }

    /// The text above the months, such as "October 2026".
    pub fn heading(&self, rules: &Rules<'_>, names: &Names) -> String {
        names.heading(self.month, Month::of(self.visible(rules).end()))
    }

    /// What assistive technology should say after an outcome: the months it turned
    /// to, and the start or both ends of a range it picked.
    pub fn announcement(
        &self,
        outcome: &Outcome,
        rules: &Rules<'_>,
        names: &Names,
    ) -> Option<String> {
        let month = outcome.month.map(|_| self.heading(rules, names));
        let range = match self.value {
            Value::Range(Some(range)) if outcome.changed => Some(names.range(range)),
            Value::Range(_) => self
                .start
                .filter(|_| outcome.started)
                .map(|start| format!("{}, {}", names.medium(start), names.range_start)),
            Value::Single(_) | Value::Multiple(_) => None,
        };
        let said: Vec<String> = month.into_iter().chain(range).collect();
        (!said.is_empty()).then(|| said.join(". "))
    }

    /// The twelve months of the year of a [`shown`](Self::shown) month, to change
    /// that month. `at` is its place, from 0. Name one with [`Names::month`].
    pub fn month_options(&self, at: u8, rules: &Rules<'_>) -> Vec<MonthOption> {
        let shown = self.month.add_months(at.into());
        (1..=12)
            .filter_map(|number| Month::new(shown.year(), number))
            .map(|month| option(month, at, month == shown, rules))
            .collect()
    }

    /// The years for the month at the same place: from `min` to `max`, or ten
    /// either side of the shown one.
    pub fn year_options(&self, at: u8, rules: &Rules<'_>) -> Vec<MonthOption> {
        let shown = self.month.add_months(at.into());
        let year = shown.year();
        let first = rules.min.map_or(year.saturating_sub(YEARS), Date::year);
        let last = rules.max.map_or(year + YEARS, Date::year);
        (first.min(year)..=last.max(year))
            .filter_map(|year| Month::new(year, shown.number()))
            .map(|month| {
                // The first and last years may lack this month.
                let near = landing(month, at, rules);
                let month = if near.year() == month.year() {
                    near
                } else {
                    month
                };
                option(month, at, month.year() == year, rules)
            })
            .collect()
    }
}

/// The month that shows in place `at` after [`Input::Show`](super::Input::Show).
fn landing(month: Month, at: u8, rules: &Rules<'_>) -> Month {
    let at = i32::from(at);
    rules.turned_to(month.add_months(-at)).add_months(at)
}

fn option(month: Month, at: u8, current: bool, rules: &Rules<'_>) -> MonthOption {
    MonthOption {
        month,
        current,
        enabled: rules.status != Status::Disabled && landing(month, at, rules) == month,
    }
}
