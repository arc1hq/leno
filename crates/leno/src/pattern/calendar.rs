// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/calendar.md")]

#[cfg(test)]
mod tests;
mod view;

use crate::Status;
use crate::behavior::choice::{self, Choice};
use crate::behavior::grid::{KeyEvent, Nav, Way};
use crate::pattern::date_field::Problem;
use crate::util::date::{Date, DateRange, Month, Weekday, Weeks};

pub use view::{Access, Day, Mark, MonthOption, week_number};

/// What is selected. The variant is also the mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Single(Option<Date>),
    /// In order, each day once.
    Multiple(Vec<Date>),
    Range(Option<DateRange>),
}

impl Value {
    fn sorted(mut self) -> Value {
        if let Value::Multiple(dates) = &mut self {
            dates.sort_unstable();
            dates.dedup();
        }
        self
    }

    /// The selected days, or the two ends of a range.
    pub fn dates(&self) -> Vec<Date> {
        match self {
            Value::Single(date) => date.iter().copied().collect(),
            Value::Multiple(dates) => dates.clone(),
            Value::Range(range) => range.map_or(vec![], |range| vec![range.start(), range.end()]),
        }
    }

    pub fn first(&self) -> Option<Date> {
        self.dates().first().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.first().is_none()
    }
}

/// How far the previous and next buttons go with several months side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Month,
    /// By as many months as are shown.
    Page,
}

/// What the app allows and how it lays the calendar out. Pass the same rules to
/// every call between two renders.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub today: Date,
    /// Only [`Status::Enabled`] lets people pick. Only [`Status::Disabled`]
    /// also stops them from looking around.
    pub status: Status,
    pub min: Option<Date>,
    pub max: Option<Date>,
    /// Days between `min` and `max` that cannot be picked. They keep focus, so
    /// that people can read them.
    pub unavailable: &'a dyn Fn(Date) -> bool,
    /// Pressing the last selected day again keeps it.
    pub required: bool,
    /// The most days that [`Value::Multiple`] takes.
    pub limit: Option<usize>,
    /// The shortest and longest range, counting both ends.
    pub min_days: u16,
    pub max_days: Option<u16>,
    /// A range may go over unavailable days. Its ends are always available.
    pub across_unavailable: bool,
    pub first_weekday: Weekday,
    /// Months side by side, at least one.
    pub months: u8,
    pub turn: Turn,
    pub weeks: Weeks,
    /// Show days of the months before and after.
    pub outside_days: bool,
}

impl Rules<'_> {
    /// Everything allowed, in one month of weeks that start on Sunday.
    pub fn new(today: Date) -> Self {
        Self {
            today,
            status: Status::Enabled,
            min: None,
            max: None,
            unavailable: &|_| false,
            required: false,
            limit: None,
            min_days: 1,
            max_days: None,
            across_unavailable: false,
            first_weekday: Weekday::Sunday,
            months: 1,
            turn: Turn::Month,
            weeks: Weeks::Needed,
            outside_days: true,
        }
    }

    fn in_bounds(&self, date: Date) -> bool {
        self.min.is_none_or(|min| date >= min) && self.max.is_none_or(|max| date <= max)
    }

    fn open(&self, date: Date) -> bool {
        self.day_problem(date).is_none()
    }

    fn length(&self, range: DateRange) -> Option<Problem> {
        let days = range.days();
        if days < i32::from(self.min_days) {
            Some(Problem::TooShort)
        } else if self.max_days.is_some_and(|max| days > i32::from(max)) {
            Some(Problem::TooLong)
        } else {
            None
        }
    }

    fn fits(&self, range: DateRange) -> bool {
        self.length(range).is_none()
    }

    fn spans(&self, range: DateRange) -> bool {
        self.range_problem(range).is_none()
    }

    fn day_problem(&self, date: Date) -> Option<Problem> {
        if self.min.is_some_and(|min| date < min) {
            Some(Problem::BeforeMin)
        } else if self.max.is_some_and(|max| date > max) {
            Some(Problem::AfterMax)
        } else {
            (self.unavailable)(date).then_some(Problem::Unavailable)
        }
    }

    fn range_problem(&self, range: DateRange) -> Option<Problem> {
        self.day_problem(range.start())
            .or_else(|| self.day_problem(range.end()))
            .or_else(|| self.length(range))
            .or_else(|| {
                let crosses = !self.across_unavailable && range.iter().any(self.unavailable);
                crosses.then_some(Problem::Unavailable)
            })
    }

    /// Why people could not pick this value, for a message. Too many days of a
    /// [`Value::Multiple`] are also [`Problem::TooLong`]. Empty values have none.
    pub fn problem(&self, value: &Value) -> Option<Problem> {
        match value {
            Value::Single(date) => self.day_problem((*date)?),
            Value::Multiple(dates) => {
                let day = dates.iter().find_map(|date| self.day_problem(*date));
                let full = self.limit.is_some_and(|limit| dates.len() > limit);
                day.or(full.then_some(Problem::TooLong))
            }
            Value::Range(range) => self.range_problem((*range)?),
        }
    }

    /// Whether people could pick this value now. Use it for a preset or a typed
    /// date. An empty value is allowed unless one is required.
    pub fn allow(&self, value: &Value) -> bool {
        self.status == Status::Enabled
            && !(self.required && value.is_empty())
            && self.problem(value).is_none()
    }

    /// The nearest month with a day between `min` and `max`.
    fn turned_to(&self, month: Month) -> Month {
        let capped = self.max.map_or(month, |max| month.min(Month::of(max)));
        self.min.map_or(capped, |min| capped.max(Month::of(min)))
    }

    fn step(&self, way: Way) -> i32 {
        let by = match self.turn {
            Turn::Month => 1,
            Turn::Page => i32::from(self.months.max(1)),
        };
        match way {
            Way::Back => -by,
            Way::Ahead => by,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key pressed on a day. Arrows, Home, End, Page Up and Page Down move.
    Key(KeyEvent),
    /// Return or Space on the focused day.
    Pick,
    /// A click or a tap on a day.
    Press(Date),
    /// The pointer is over a day, or has left the days.
    Hover(Option<Date>),
    /// Keyboard focus landed on a day by other means, such as Tab.
    Focus(Date),
    /// Give up a range that has only a start.
    Escape,
    /// The previous or next button.
    Turn(Way),
    /// A month chosen from [`Calendar::month_options`] or
    /// [`Calendar::year_options`], and the place of the month it replaces.
    Show { month: Month, at: u8 },
}

/// A change that the app may refuse in [`Calendar::on_if`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change<'a> {
    Value(&'a Value),
    /// The first month shown.
    Month(Month),
}

/// What an input did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is its own answer")]
pub struct Outcome {
    /// The calendar used the input. Let other keys through when it did not.
    pub handled: bool,
    /// [`Calendar::value`] is new. Tell the app.
    pub changed: bool,
    /// A range has its first end. The next press is the other one.
    pub started: bool,
    /// A day or a whole range was picked, maybe the one that already was. A
    /// popup can close.
    pub picked: bool,
    /// The months turned to this first one. Announce the heading.
    pub month: Option<Month>,
    /// Move keyboard focus to this day, once it is drawn.
    pub focus: Option<Date>,
}

impl Outcome {
    fn handled(handled: bool) -> Self {
        Self {
            handled,
            ..Self::default()
        }
    }
}

type Accept<'a> = &'a mut dyn FnMut(Change<'_>) -> bool;

/// The months shown, the focused day and the selection of one calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    value: Value,
    month: Month,
    focused: Option<Date>,
    start: Option<Date>,
    hover: Option<Date>,
}

impl Calendar {
    /// Opens on the month of the selection, or else on today's.
    pub fn new(value: Value, rules: &Rules<'_>) -> Self {
        let mut calendar = Self {
            value: value.sorted(),
            month: Month::of(rules.today),
            focused: None,
            start: None,
            hover: None,
        };
        calendar.restart(rules);
        calendar
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    /// Take over the value that the app holds. Call it on every render: a value
    /// the app refused then goes back. A new value ends a range being picked,
    /// and leaves the months where they are.
    pub fn set_value(&mut self, value: Value) {
        let value = value.sorted();
        if value != self.value {
            self.value = value;
            self.start = None;
            self.hover = None;
        }
    }

    /// The first month shown.
    pub fn month(&self) -> Month {
        self.month
    }

    /// Show a month that the app holds.
    pub fn set_month(&mut self, month: Month) {
        self.month = month;
    }

    /// The start of a range that waits for its end. Marks are a preview until then.
    pub fn range_start(&self) -> Option<Date> {
        self.start
    }

    /// Start over for a popup that opens: no focused day, no half-picked range,
    /// and the months of the selection or today. Focus [`stop`](Self::stop) next.
    pub fn restart(&mut self, rules: &Rules<'_>) {
        self.focused = None;
        self.start = None;
        self.hover = None;
        let date = self.value.first().unwrap_or(rules.today);
        self.month = Month::of(date.within(rules.min, rules.max));
    }

    /// Show a day that was typed or set elsewhere, and make it the Tab stop.
    pub fn reveal(&mut self, date: Date, rules: &Rules<'_>) {
        let date = date.within(rules.min, rules.max);
        self.month = self.month_for(date, rules);
        self.focused = Some(date);
        self.hover = None;
    }

    /// The first month to show so that `date` is among the months.
    fn month_for(&self, date: Date, rules: &Rules<'_>) -> Month {
        let month = Month::of(date);
        let count = i32::from(rules.months.max(1));
        let ahead = self.month.months_until(month);
        if (0..count).contains(&ahead) {
            return self.month;
        }
        match rules.turn {
            Turn::Page => self.month.add_months(ahead.div_euclid(count) * count),
            Turn::Month if ahead < 0 => month,
            Turn::Month => month.add_months(1 - count),
        }
    }

    pub fn on(&mut self, input: Input, rules: &Rules<'_>) -> Outcome {
        self.on_if(input, rules, |_| true)
    }

    /// Like [`on`](Self::on), for an app that decides at once. A refused change
    /// leaves the value or the month, and focus stays on a day that shows.
    pub fn on_if(
        &mut self,
        input: Input,
        rules: &Rules<'_>,
        mut accept: impl FnMut(Change<'_>) -> bool,
    ) -> Outcome {
        if rules.status == Status::Disabled {
            return Outcome::default();
        }
        match input {
            Input::Key(event) => self.key(event, rules, &mut accept),
            Input::Pick => self.stop(rules).map_or_else(Outcome::default, |date| {
                self.press(date, rules, &mut accept)
            }),
            Input::Press(date) => self.press(date, rules, &mut accept),
            Input::Hover(date) => {
                let before = self.range(rules);
                self.hover = date;
                Outcome::handled(self.range(rules) != before)
            }
            Input::Focus(date) => {
                let lands = self.shows(date, rules) && rules.in_bounds(date);
                if lands {
                    self.focused = Some(date);
                }
                Outcome::handled(lands)
            }
            Input::Escape => {
                self.hover = None;
                Outcome::handled(self.start.take().is_some())
            }
            Input::Turn(way) => {
                let month = self.can_turn(way, rules).then(|| {
                    let month = self.month.add_months(rules.step(way));
                    self.turn(month, &mut accept)
                });
                Outcome {
                    month: month.flatten(),
                    ..Outcome::handled(true)
                }
            }
            Input::Show { month, at } => Outcome {
                month: self.turn(
                    rules.turned_to(month.add_months(-i32::from(at))),
                    &mut accept,
                ),
                ..Outcome::handled(true)
            },
        }
    }

    fn turn(&mut self, month: Month, accept: Accept<'_>) -> Option<Month> {
        if month == self.month || !accept(Change::Month(month)) {
            return None;
        }
        self.month = month;
        Some(month)
    }

    fn key(&mut self, event: KeyEvent, rules: &Rules<'_>, accept: Accept<'_>) -> Outcome {
        let (Some(nav), Some(from)) = (Nav::from_event(event), self.stop(rules)) else {
            return Outcome::default();
        };
        let by = |way| match way {
            Way::Back => -1,
            Way::Ahead => 1,
        };
        let to = match nav {
            Nav::Left => from.add_days(-1),
            Nav::Right => from.add_days(1),
            Nav::Up => from.add_days(-7),
            Nav::Down => from.add_days(7),
            Nav::RowStart => from.start_of_week(rules.first_weekday),
            Nav::RowEnd => from.end_of_week(rules.first_weekday),
            Nav::First => Month::of(from).first(),
            Nav::Last => Month::of(from).last(),
            Nav::Page(way) if !event.modifiers.shift => from.add_months(by(way)),
            Nav::Page(way) | Nav::BigPage(way) => from.add_years(by(way)),
        };
        let mut outcome = Outcome::handled(true);
        self.hover = None;
        self.go(to.within(rules.min, rules.max), rules, accept, &mut outcome);
        outcome.focus = outcome.focus.filter(|date| *date != from);
        outcome
    }

    /// Focus a day, in the month that has it.
    fn go(&mut self, date: Date, rules: &Rules<'_>, accept: Accept<'_>, outcome: &mut Outcome) {
        if !self.shows(date, rules) {
            outcome.month = self.turn(self.month_for(date, rules), accept);
            if outcome.month.is_none() {
                return;
            }
        }
        self.focused = Some(date);
        outcome.focus = Some(date);
    }

    fn press(&mut self, date: Date, rules: &Rules<'_>, accept: Accept<'_>) -> Outcome {
        let mut outcome = Outcome::handled(true);
        if !rules.in_bounds(date) {
            return outcome;
        }
        if rules.status == Status::Enabled && rules.open(date) {
            self.pick(date, rules, accept, &mut outcome);
        }
        self.go(date, rules, accept, &mut outcome);
        outcome
    }

    fn pick(&mut self, date: Date, rules: &Rules<'_>, accept: Accept<'_>, outcome: &mut Outcome) {
        let (choice, wrap): (_, fn(&[Date]) -> Value) = match &self.value {
            Value::Single(held) => (Choice::single(*held), |dates| {
                Value::Single(dates.first().copied())
            }),
            Value::Multiple(held) => {
                let choice = Choice::multiple(held.clone());
                let limit = rules.limit.unwrap_or(usize::MAX);
                (choice.limited_to(limit), |dates| {
                    Value::Multiple(dates.to_vec()).sorted()
                })
            }
            Value::Range(_) => return self.pick_end(date, rules, accept, outcome),
        };
        let mut choice = if rules.required {
            choice.required()
        } else {
            choice
        };
        let press = choice::Input::Press(date);
        let mut refused = false;
        outcome.changed = choice.on_if(
            press,
            |_| true,
            |next| {
                refused = !accept(Change::Value(&wrap(next)));
                !refused
            },
        );
        if outcome.changed {
            self.value = wrap(choice.value());
        }
        outcome.picked = !refused && self.value == Value::Single(Some(date));
    }

    /// The first press starts a range and the next one ends it, on either side.
    /// An end that the rules or the app refuse keeps the start.
    fn pick_end(
        &mut self,
        date: Date,
        rules: &Rules<'_>,
        accept: Accept<'_>,
        outcome: &mut Outcome,
    ) {
        let Some(start) = self.start else {
            self.start = Some(date);
            self.hover = None;
            outcome.started = true;
            return;
        };
        let range = DateRange::new(start, date);
        let value = Value::Range(Some(range));
        let same = value == self.value;
        if rules.spans(range) && (same || accept(Change::Value(&value))) {
            self.value = value;
            self.start = None;
            self.hover = None;
            outcome.changed = !same;
            outcome.picked = true;
        }
    }
}
