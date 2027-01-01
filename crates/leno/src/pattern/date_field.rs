// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/date-field.md")]

mod format;
mod parts;
mod read;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use crate::Status;
use crate::behavior::roving::{Arrow, Key, KeyEvent};
use crate::util::date::{Date, DateTime, ENGLISH, Names, Time};

pub use crate::util::date::Part;
pub use format::Format;
use format::{Token, digit, same_start};
use parts::{Parts, Typing};

/// What a field holds once every part is filled. Its [`Format`] decides which.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Date(Date),
    Time(Time),
    DateTime(DateTime),
}

impl From<Date> for Value {
    fn from(date: Date) -> Self {
        Value::Date(date)
    }
}

impl From<Time> for Value {
    fn from(time: Time) -> Self {
        Value::Time(time)
    }
}

impl From<DateTime> for Value {
    fn from(both: DateTime) -> Self {
        Value::DateTime(both)
    }
}

/// ISO 8601.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Date(date) => date.fmt(f),
            Value::Time(time) => time.fmt(f),
            Value::DateTime(both) => both.fmt(f),
        }
    }
}

impl Value {
    pub fn date(self) -> Option<Date> {
        match self {
            Value::Date(date) => Some(date),
            Value::DateTime(both) => Some(both.date),
            Value::Time(_) => None,
        }
    }

    pub fn time(self) -> Option<Time> {
        match self {
            Value::Time(time) => Some(time),
            Value::DateTime(both) => Some(both.time),
            Value::Date(_) => None,
        }
    }

    /// The later of two lower limits, such as `min` and the start of a range.
    #[must_use]
    fn later(self, other: Value) -> Value {
        if self.against(other) == Ordering::Less {
            other
        } else {
            self
        }
    }

    /// The order of what both have. A limit that is a date takes its whole day,
    /// and one that is a time holds on every day.
    fn against(self, limit: Value) -> Ordering {
        match (self, limit) {
            (Value::DateTime(value), Value::DateTime(limit)) => value.cmp(&limit),
            _ => self
                .date()
                .zip(limit.date())
                .map(|(value, limit)| value.cmp(&limit))
                .or_else(|| {
                    let times = self.time().zip(limit.time());
                    times.map(|(value, limit)| value.cmp(&limit))
                })
                .unwrap_or(Ordering::Equal),
        }
    }
}

/// What the app allows and the words of its language. Cheap to clone, for the
/// handlers of a renderer.
#[derive(Clone)]
pub struct Rules {
    /// Where an empty part starts, and the century of a year with two digits.
    pub today: Date,
    /// English without any.
    pub names: Option<Rc<Names>>,
    /// Only [`Status::Enabled`] takes edits. Only [`Status::Disabled`] also
    /// keeps focus from moving.
    pub status: Status,
    /// People can type a value past the limits. [`DateField::problem`] tells.
    pub min: Option<Value>,
    pub max: Option<Value>,
    /// Days in between that cannot be chosen.
    pub unavailable: Option<Rc<dyn Fn(Date) -> bool>>,
}

impl Rules {
    /// Every value allowed, with English names.
    pub fn new(today: Date) -> Self {
        Self {
            today,
            names: None,
            status: Status::Enabled,
            min: None,
            max: None,
            unavailable: None,
        }
    }

    /// The names that count: the app's or the English ones.
    pub fn words(&self) -> &Names {
        self.names.as_deref().unwrap_or(&ENGLISH)
    }

    /// The rules of the end of a range: the same, and not before `start`. A range
    /// of times may pass midnight, so its end stays free.
    #[must_use]
    pub fn starting(mut self, start: Option<Value>) -> Self {
        if let Some(start) = start.filter(|start| start.date().is_some()) {
            self.min = Some(self.min.map_or(start, |min| min.later(start)));
        }
        self
    }

    /// The limit that a problem is about, for its message. It reads as the
    /// field does, except that a date alone never gets a time.
    pub fn limit(&self, problem: Problem, format: &Format) -> Option<String> {
        let limit = match problem {
            Problem::BeforeMin => self.min,
            Problem::AfterMax => self.max,
            Problem::Partial
            | Problem::Unreadable
            | Problem::Unavailable
            | Problem::TooShort
            | Problem::TooLong => None,
        }?;
        let both = format.has(Part::Day) && format.has(Part::Hour);
        match limit {
            Value::Date(date) if both => Some(self.words().medium(date)),
            Value::Time(time) if both => {
                let clock = if format.twelve() {
                    Format::time()
                } else {
                    Format::time_24()
                };
                clock.write(time.into(), self.words())
            }
            Value::Date(_) | Value::Time(_) | Value::DateTime(_) => {
                format.write(limit, self.words())
            }
        }
    }

    fn blocks(&self, date: Date) -> bool {
        self.unavailable.as_ref().is_some_and(|blocks| blocks(date))
    }
}

impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rules")
            .field("today", &self.today)
            .field("status", &self.status)
            .field("min", &self.min)
            .field("max", &self.max)
            .finish_non_exhaustive()
    }
}

/// Why a field or a range is not valid. An empty field has no problem. Check that
/// it is filled in the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Some parts are still empty.
    Partial,
    /// The text just pasted was no date or time, and the value stayed. Show it at
    /// once. The next key, paste or focus ends it.
    Unreadable,
    BeforeMin,
    AfterMax,
    Unavailable,
    /// A range has too few or too many days. Only the rules of a
    /// [calendar](crate::pattern::calendar::Rules::problem) tell.
    TooShort,
    TooLong,
}

/// Out of a field at one of its ends, or into the one that reads on from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Ahead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input<'a> {
    /// A key without text. Left and Right change parts. Up, Down, Page Up, Page
    /// Down, Home and End change the active one.
    Key(KeyEvent),
    /// Typed or dictated text, after an input method is done with it. A whole
    /// value in one piece, as autofill sends it, replaces every part.
    Type(&'a str),
    /// Erase the last digit, then the part, then go back a part.
    Backspace,
    /// Empty the active part.
    Delete,
    /// Empty every part.
    Clear,
    Paste(&'a str),
    /// Focus landed on a part by a press or Tab.
    Focus(Part),
    /// Focus came over from a field that set [`Outcome::leave`]. Ahead lands on
    /// the first part and back on the last one.
    Enter(Way),
    /// Focus left the field.
    Blur,
    /// Return. Settle what is typed before a form reads the value.
    Commit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The field used the input. Let other keys through when it did not.
    pub handled: bool,
    /// [`DateField::value`] is new. Tell the app.
    pub changed: bool,
    /// The pasted text was no date or time, or the app turned the value down.
    pub refused: bool,
    /// Move keyboard focus to this part.
    pub focus: Option<Part>,
    /// The input went past the first or last part. The end of a range can take
    /// focus then, with [`Input::Enter`]. A field on its own ignores it.
    pub leave: Option<Way>,
}

/// One part to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub part: Part,
    /// What it shows, which is the placeholder while it is empty.
    pub text: String,
    pub empty: bool,
    /// Keys go here. Draw it only while the field has focus.
    pub active: bool,
    /// The accessible name, value, limits and value text. AM is 0 and PM is 1.
    pub name: String,
    pub value: Option<u16>,
    pub min: u16,
    pub max: u16,
    pub value_text: String,
    /// The field has a value, so that no part shows its placeholder.
    filled: bool,
}

impl Segment {
    /// The widest texts this part shows, with a zero for any digit. Reserve room
    /// for each of them and use tabular digits, so that typing moves nothing.
    ///
    /// Placeholders are often wider than digits. They take no room once the field
    /// has a value, which would otherwise read as unevenly spaced.
    pub fn widest(&self, names: &Names) -> Vec<String> {
        let placeholder = (!self.filled || self.empty).then(|| names.placeholder(self.part));
        let mut texts: Vec<String> = placeholder.into_iter().map(str::to_owned).collect();
        match self.part {
            Part::Period => texts.extend(names.periods.iter().map(ToString::to_string)),
            Part::Year => texts.push("0000".to_owned()),
            Part::Month | Part::Day | Part::Hour | Part::Minute | Part::Second => {
                texts.push("00".to_owned());
            }
        }
        texts
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// The text between parts. Hide it from assistive technology.
    Text(String),
    Segment(Segment),
}

/// The parts of one field and the one that keys go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateField {
    format: Format,
    value: Option<Value>,
    parts: Parts,
    typing: Option<Typing>,
    active: Part,
    /// A part just filled up and passed focus on. The separator people type
    /// out of habit then does not skip another.
    advanced: bool,
    /// The last paste was no date or time.
    unreadable: bool,
    /// The input being handled went past an end.
    leave: Option<Way>,
}

/// Text from here on may be a whole value and not only what fits a part or two.
const WHOLE: usize = 8;

impl DateField {
    pub fn new(format: Format, value: Option<Value>) -> Self {
        let value = value.and_then(|value| format.fit(value));
        Self {
            active: format.first(),
            parts: Parts::of(value, &format),
            value,
            format,
            typing: None,
            advanced: false,
            unreadable: false,
            leave: None,
        }
    }

    pub fn format(&self) -> &Format {
        &self.format
    }

    /// Change the format and keep the value as far as it fits.
    pub fn set_format(&mut self, format: Format) {
        if format != self.format {
            let active = self.active;
            *self = Self::new(format, self.value);
            self.activate(active);
        }
    }

    /// Nothing while a part is empty. A part that may take another digit holds
    /// its change back, so a year is not 2, 20 and 202 on the way to 2026.
    pub fn value(&self) -> Option<Value> {
        self.value
    }

    /// Take over the value that the app holds. Call it on every render: a value
    /// the app refused then goes back. The same value leaves half-typed parts.
    pub fn set_value(&mut self, value: Option<Value>) {
        let value = value.and_then(|value| self.format.fit(value));
        if value != self.value {
            self.value = value;
            self.unreadable = false;
            self.restore();
        }
    }

    fn restore(&mut self) {
        self.parts = Parts::of(self.value, &self.format);
        self.typing = None;
    }

    /// The part that keys go to, and where focus enters the field.
    pub fn active(&self) -> Part {
        self.active
    }

    /// Whether no part holds anything.
    pub fn is_empty(&self) -> bool {
        self.typing.is_none() && self.format.parts().all(|part| self.parts[part].is_none())
    }

    /// Show it once focus leaves, as a field being typed is often not valid yet.
    /// Only [`Problem::Unreadable`] is for now.
    pub fn problem(&self, rules: &Rules) -> Option<Problem> {
        if self.unreadable {
            return Some(Problem::Unreadable);
        }
        let Some(value) = self.value else {
            return (!self.is_empty()).then_some(Problem::Partial);
        };
        let past =
            |limit: Option<Value>, side| limit.is_some_and(|limit| value.against(limit) == side);
        if past(rules.min, Ordering::Less) {
            Some(Problem::BeforeMin)
        } else if past(rules.max, Ordering::Greater) {
            Some(Problem::AfterMax)
        } else if value.date().is_some_and(|date| rules.blocks(date)) {
            Some(Problem::Unavailable)
        } else {
            None
        }
    }

    /// The parts and the text between them, in the order of the format.
    pub fn pieces(&self, names: &Names) -> Vec<Piece> {
        let piece = |token: &Token| match token {
            Token::Text(text) => Piece::Text(text.clone()),
            Token::Part { part, padded } => Piece::Segment(self.segment(*part, *padded, names)),
        };
        self.format.tokens().iter().map(piece).collect()
    }

    fn segment(&self, part: Part, padded: bool, names: &Names) -> Segment {
        let value = self.parts[part];
        let typed = self.typing.as_ref().filter(|typing| typing.part == part);
        let shown = value.map(|value| format::shown(part, value, padded, names));
        let text = typed.map(|typing| typing.text.clone()).or(shown);
        let (min, max) = self.parts.limits(part, &self.format);
        Segment {
            part,
            empty: text.is_none(),
            text: text.unwrap_or_else(|| names.placeholder(part).to_owned()),
            active: part == self.active,
            name: names.part(part).to_owned(),
            value,
            min,
            max,
            filled: self.value.is_some(),
            value_text: value.map_or_else(
                || names.empty.to_string(),
                |value| match part {
                    Part::Month => u8::try_from(value)
                        .map_or_else(|_| String::new(), |month| names.month(month).to_owned()),
                    Part::Year
                    | Part::Day
                    | Part::Hour
                    | Part::Minute
                    | Part::Second
                    | Part::Period => format::shown(part, value, false, names),
                },
            ),
        }
    }

    /// The whole field as text, for the clipboard or an accessible value.
    /// Nothing while the field is empty.
    pub fn text(&self, names: &Names) -> Option<String> {
        let text = |piece| match piece {
            Piece::Text(text) => text,
            Piece::Segment(segment) => segment.text,
        };
        (!self.is_empty()).then(|| self.pieces(names).into_iter().map(text).collect())
    }

    pub fn on(&mut self, input: Input<'_>, rules: &Rules) -> Outcome {
        self.on_if(input, rules, |_| true)
    }

    /// Like [`on`](Self::on), for an app that decides at once. It is asked at
    /// most once for an input. A refused value puts the parts back.
    pub fn on_if(
        &mut self,
        input: Input<'_>,
        rules: &Rules,
        accept: impl FnOnce(Option<Value>) -> bool,
    ) -> Outcome {
        if rules.status == Status::Disabled {
            return Outcome::default();
        }
        let before = self.clone();
        let edits = rules.status == Status::Enabled;
        let mut outcome = Outcome {
            handled: true,
            ..Outcome::default()
        };
        let advanced = std::mem::take(&mut self.advanced);
        self.unreadable &= match input {
            Input::Blur => true,
            Input::Focus(part) => part == self.active,
            Input::Key(_)
            | Input::Type(_)
            | Input::Backspace
            | Input::Delete
            | Input::Clear
            | Input::Paste(_)
            | Input::Enter(_)
            | Input::Commit => false,
        };
        match input {
            Input::Key(event) => outcome.handled = self.key(event, edits, rules),
            // The host may report the focus that this field just asked for.
            Input::Focus(part) if part == self.active => self.advanced = advanced,
            Input::Focus(part) => {
                self.finish(rules);
                self.activate(part);
            }
            Input::Enter(way) => {
                self.finish(rules);
                self.active = match way {
                    Way::Ahead => self.format.first(),
                    Way::Back => self.format.last(),
                };
                self.advanced = way == Way::Ahead;
            }
            Input::Blur | Input::Commit => self.finish(rules),
            _ if !edits => {}
            Input::Type(text) => {
                let whole = text.chars().nth(WHOLE - 1).is_some();
                let whole = whole.then(|| self.format.read(text, rules.words(), rules.today));
                if let Some(value) = whole.flatten() {
                    self.fill(value);
                    // Typing it would end here too.
                    self.active = self.format.last();
                    self.leave = Some(Way::Ahead);
                } else {
                    self.insert(text, advanced, rules);
                }
            }
            Input::Backspace => self.erase(rules),
            Input::Delete => self.empty(),
            Input::Clear => {
                self.parts = Parts::default();
                self.typing = None;
            }
            Input::Paste(text) => {
                if let Some(value) = self.format.read(text, rules.words(), rules.today) {
                    self.fill(value);
                } else {
                    self.unreadable = true;
                    outcome.refused = true;
                }
            }
        }
        self.settle(&before, accept, &mut outcome);
        outcome.focus = (self.active != before.active).then_some(self.active);
        outcome.leave = self.leave.take();
        outcome
    }

    fn fill(&mut self, value: Value) {
        self.parts = Parts::of(Some(value), &self.format);
        self.typing = None;
    }

    /// Make the parts into the value, unless one may take another digit.
    fn settle(
        &mut self,
        before: &DateField,
        accept: impl FnOnce(Option<Value>) -> bool,
        outcome: &mut Outcome,
    ) {
        if self.typing.is_some() {
            return;
        }
        let next = self.parts.value(&self.format);
        if next == self.value {
            return;
        }
        if accept(next) {
            self.value = next;
            outcome.changed = true;
            return;
        }
        outcome.refused = true;
        if self.value.is_some() {
            self.restore();
        } else {
            self.parts.clone_from(&before.parts);
        }
    }

    /// Send keys to this part, when the format has it. An [`Input::Focus`] also
    /// settles what is typed.
    pub fn activate(&mut self, part: Part) {
        if self.format.has(part) {
            self.active = part;
        }
    }

    /// Go to the next part, or the one before. False at the ends.
    fn go(&mut self, way: Way) -> bool {
        let parts: Vec<Part> = self.format.parts().collect();
        let at = parts.iter().position(|part| *part == self.active);
        let to = at.and_then(|at| {
            at.checked_add_signed(match way {
                Way::Ahead => 1,
                Way::Back => -1,
            })
        });
        if let Some(part) = to.and_then(|to| parts.get(to)) {
            self.active = *part;
            return true;
        }
        self.leave = Some(way);
        false
    }

    fn key(&mut self, event: KeyEvent, edits: bool, rules: &Rules) -> bool {
        if event.ignored() || event.modifiers.command {
            return false;
        }
        let by = match event.key {
            Key::Arrow(arrow) => match arrow.inline(event.rtl) {
                side @ (Arrow::Left | Arrow::Right) => {
                    self.finish(rules);
                    self.go(if side == Arrow::Right {
                        Way::Ahead
                    } else {
                        Way::Back
                    });
                    return true;
                }
                Arrow::Up => 1,
                Arrow::Down => -1,
            },
            Key::PageUp => parts::page(self.active),
            Key::PageDown => -parts::page(self.active),
            Key::Home | Key::End => 0,
            Key::Other => return false,
        };
        if !edits {
            return true;
        }
        let (min, max) = self.parts.limits(self.active, &self.format);
        let next = match event.key {
            Key::Home => min,
            Key::End => max,
            Key::Arrow(_) | Key::PageUp | Key::PageDown | Key::Other => {
                let today = parts::today(self.active, rules.today);
                let start = today.unwrap_or(if by > 0 { min } else { max });
                parts::step(self.parts[self.active], by, (min, max), start.min(max))
            }
        };
        self.typing = None;
        self.parts[self.active] = Some(next);
        self.parts.clamp_day();
        true
    }

    /// Settle a part that could have taken another digit.
    fn finish(&mut self, rules: &Rules) {
        let Some(typing) = self.typing.take() else {
            return;
        };
        if typing.part == Part::Year && typing.text.len() <= 2 && typing.text != "0" {
            let year = typing.text.parse().ok();
            self.parts[Part::Year] = year.map(|year| read::full_year(year, rules.today));
        }
        self.parts.clamp_day();
    }

    fn insert(&mut self, text: &str, mut advanced: bool, rules: &Rules) {
        for c in text.chars() {
            let passed = std::mem::take(&mut advanced);
            if let Some(digit) = digit(c).filter(|_| self.active != Part::Period) {
                if self.digit(digit) {
                    advanced = self.go(Way::Ahead);
                    if !advanced {
                        break;
                    }
                }
            } else if let Some(period) = self.period(c, rules.words()) {
                self.finish(rules);
                self.parts[Part::Period] = Some(period);
                if self.active == Part::Period {
                    advanced = self.go(Way::Ahead);
                }
            } else if self.format.separates(c) {
                // Nothing to leave behind, as after a part that moved on by itself.
                if passed || (self.typing.is_none() && self.parts[self.active].is_none()) {
                    // So that " - " between two dates is one separator.
                    advanced = passed;
                    continue;
                }
                self.finish(rules);
                if !self.go(Way::Ahead) {
                    break;
                }
            }
        }
        self.advanced = advanced;
    }

    /// Add a digit to the active part, or start it over when the number would
    /// not fit. True once no other digit could follow.
    fn digit(&mut self, digit: char) -> bool {
        let (part, (_, max)) = (self.active, self.parts.limits(self.active, &self.format));
        let length = if part == Part::Year { 4 } else { 2 };
        let typed = self.typing.take().filter(|typing| typing.part == part);
        let mut text = typed.map(|typing| typing.text).unwrap_or_default();
        text.push(digit);
        let number = |text: &str| text.parse().unwrap_or(u16::MAX);
        if text.len() > length || number(&text) > max {
            text = digit.to_string();
        }
        let done = text.len() >= length || number(&text).saturating_mul(10) > max;
        self.enter(part, &text);
        if !done {
            self.typing = Some(Typing { part, text });
        }
        if done || part != Part::Year {
            // February 29 stays while its leap year is typed.
            self.parts.clamp_day();
        }
        done
    }

    /// Fill a part with typed digits. A lone zero is not a month yet.
    fn enter(&mut self, part: Part, text: &str) {
        let (min, max) = self.parts.limits(part, &self.format);
        let number = text.parse().ok();
        self.parts[part] = number.filter(|number| (min..=max).contains(number));
    }

    /// The half of the day that a letter means, in the app's language or English.
    fn period(&self, c: char, names: &Names) -> Option<u16> {
        if !c.is_alphabetic() || !self.format.has(Part::Period) {
            return None;
        }
        let [am, pm] = &names.periods;
        let local = (same_start(am, c), same_start(pm, c));
        match local {
            (true, false) => Some(0),
            (false, true) => Some(1),
            // Both names may start alike, so English decides.
            _ if same_start("am", c) => Some(0),
            _ if same_start("pm", c) => Some(1),
            _ => None,
        }
    }

    fn erase(&mut self, rules: &Rules) {
        let part = self.active;
        if let Some(mut typing) = self.typing.take_if(|typing| typing.text.len() > 1) {
            typing.text.pop();
            self.enter(part, &typing.text);
            self.typing = Some(typing);
        } else if self.typing.is_some() || self.parts[part].is_some() {
            self.empty();
        } else {
            self.finish(rules);
            self.go(Way::Back);
        }
    }

    fn empty(&mut self) {
        self.typing = None;
        self.parts[self.active] = None;
    }
}
