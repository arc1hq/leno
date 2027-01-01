// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/wheel-picker.md")]

#[cfg(test)]
mod tests;

pub use super::roving::Nav;
use super::typeahead::Typeahead;
use crate::{
    Ms,
    util::{
        gesture::{Spring, project_distance, rubber_band, unresist},
        velocity::VelocityTracker,
    },
};
use std::f64::consts::TAU;

pub const SLOP: f32 = 4.0;
/// How long a mouse wheel or trackpad rests before the picker settles.
pub const QUIET: Ms = Ms(120);
/// The share of its speed that a flicked wheel keeps each millisecond.
const RATE: f32 = 0.996;
/// The spring for moves without a flick, in seconds.
const RESPONSE: f64 = 0.35;
const LONGEST: f64 = 1.6;
/// How close to its place a wheel counts as settled, in options.
const NEAR: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// A press, measured along the wheel from its center. Options grow with it.
    Down {
        at: f32,
    },
    Move {
        at: f32,
    },
    Up,
    /// Put back the option from before the press or the scroll.
    Cancel,
    /// Scroll by this distance, toward later options if positive.
    Wheel {
        delta: f32,
    },
    /// Move by whole options, such as one for each notch of a mouse wheel.
    Step(isize),
    Key(Nav),
    /// Pick an option by its index, such as for an accessibility action.
    Pick(usize),
    /// Time has passed. Send it each frame while the wheel is `moving`, and at
    /// `wake_at`.
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// This option is at the center now. A turning wheel selects each option it
    /// passes.
    Select(usize),
    /// The wheel came to rest on a new option.
    Commit(usize),
}

/// An option to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visible {
    pub index: usize,
    /// Its distance from the center, in options.
    pub offset: f32,
}

/// A wheel that turns by itself, for a renderer that animates it without a
/// `Tick` for each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    /// Where it comes to rest, counted like [`WheelPicker::position`].
    pub to: f32,
    /// How fast it started, in options per second.
    pub speed: f32,
    /// The response in seconds of the critically damped spring that it follows.
    pub response: f32,
}

/// Finds options as people type. Numbers match with and without their leading
/// zeros, so both "9" and "09" find "09".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    short: Typeahead,
    full: Typeahead,
}

impl Typed {
    /// The option to [`Input::Pick`]. `labels` has `None` for disabled options,
    /// and `at` is the selected one.
    pub fn key(
        &mut self,
        c: char,
        now: Ms,
        labels: &[Option<&str>],
        at: Option<usize>,
    ) -> Option<usize> {
        let digits = |label: &str| label.bytes().all(|b| b.is_ascii_digit());
        let short: Vec<Option<&str>> = labels
            .iter()
            .map(|label| {
                let label = label.as_ref()?.trim();
                match label.trim_start_matches('0') {
                    "" if !label.is_empty() => Some("0"),
                    rest if digits(label) => Some(rest),
                    _ => Some(label),
                }
            })
            .collect();
        let full = self.full.key(c, now, labels, at);
        self.short.key(c, now, &short, at).or(full)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Press {
    origin: f32,
    /// The position under the pointer, before the band.
    from: f64,
    /// The option to go back to.
    before: usize,
    /// The press stopped a wheel that was turning.
    caught: bool,
    dragging: bool,
    speed: VelocityTracker,
}

#[derive(Clone, Debug, PartialEq)]
enum Motion {
    Rest,
    Press(Press),
    Scroll {
        until: Ms,
    },
    Settle {
        slot: i64,
        spring: Spring,
        since: Ms,
        /// What the spring started with, in options per millisecond and seconds.
        speed: f64,
        response: f64,
    },
}

/// A wheel of options, where the one at the center is selected.
///
/// Positions count options: 2.5 is halfway from the third to the fourth. On a
/// wheel that goes around they run on, and each `slot` stands for the option at
/// its remainder.
#[derive(Clone, Debug, PartialEq)]
pub struct WheelPicker {
    enabled: Vec<bool>,
    selected: usize,
    committed: usize,
    row: f32,
    rows: usize,
    loops: bool,
    animated: bool,
    position: f64,
    motion: Motion,
}

impl WheelPicker {
    pub fn new(count: usize, selected: usize) -> Self {
        let selected = selected.min(count.saturating_sub(1));
        Self {
            enabled: vec![true; count],
            selected,
            committed: selected,
            row: 36.0,
            rows: 5,
            loops: false,
            animated: true,
            position: real(slot_of(selected)),
            motion: Motion::Rest,
        }
    }

    /// Go around from the last option to the first. A wheel that shows all its
    /// options at once stays a plain list, so none appears twice.
    #[must_use]
    pub fn looping(mut self, loops: bool) -> Self {
        self.loops = loops;
        self
    }

    /// Set the height of an option and how many are in view, which also is the
    /// distance that Page Up and Page Down move, less one.
    pub fn measure(&mut self, row: f32, rows: usize) {
        if row.is_finite() && row > 0.0 {
            self.row = row;
        }
        self.rows = rows.max(1);
    }

    /// Without animation, the wheel jumps to its place once released.
    pub fn set_animated(&mut self, animated: bool) {
        self.animated = animated;
    }

    /// Change the options, such as the days when the month changes. Returns the
    /// option it moved to if the selected one is gone.
    pub fn set_options(
        &mut self,
        count: usize,
        enabled: impl Fn(usize) -> bool,
        now: Ms,
    ) -> Option<usize> {
        let same_count = count == self.enabled.len();
        self.enabled = (0..count).map(enabled).collect();
        if same_count {
            return None;
        }
        let last = count.saturating_sub(1);
        if let Motion::Press(press) = &mut self.motion {
            press.before = press.before.min(last);
        }
        let gone = self.selected > last;
        if gone {
            let near = self.near_enabled(real(slot_of(last)));
            self.selected = near.map_or(last, |slot| self.option(slot));
            self.committed = self.selected;
        }
        match self.motion {
            Motion::Rest => self.position = real(slot_of(self.selected)),
            Motion::Settle { .. } => self.settle(self.nearest_copy(self.selected), 0.0, now),
            Motion::Press(_) | Motion::Scroll { .. } => {}
        }
        (gone && count > 0).then_some(self.selected)
    }

    /// Show a value that the app set. Ignored while a hand is on the wheel.
    pub fn set(&mut self, index: usize, now: Ms) {
        let held = matches!(self.motion, Motion::Press(_) | Motion::Scroll { .. });
        if held || index == self.selected || index >= self.enabled.len() {
            return;
        }
        self.advance(now);
        self.selected = index;
        self.committed = index;
        self.settle(self.nearest_copy(index), 0.0, now);
    }

    pub fn selected(&self) -> Option<usize> {
        (!self.enabled.is_empty()).then_some(self.selected)
    }

    pub fn is_enabled(&self, index: usize) -> bool {
        self.enabled.get(index).copied().unwrap_or(false)
    }

    /// The options in view, from first to last.
    pub fn visible(&self) -> impl Iterator<Item = Visible> + '_ {
        let half = real(i64::try_from(self.rows).unwrap_or(i64::MAX)) / 2.0;
        self.between(self.position - half, self.position + half)
    }

    /// The place at the center. It counts options from the first one, and runs on
    /// past the last while a looping wheel turns.
    pub fn position(&self) -> f32 {
        narrow(self.position)
    }

    /// How the wheel turns by itself. `None` while it rests or is in a hand.
    pub fn turn(&self) -> Option<Turn> {
        match self.motion {
            Motion::Settle {
                slot,
                speed,
                response,
                ..
            } => Some(Turn {
                to: narrow(real(slot)),
                speed: narrow(speed * 1000.0),
                response: narrow(response),
            }),
            Motion::Rest | Motion::Press(_) | Motion::Scroll { .. } => None,
        }
    }

    /// The options that are in view until the wheel rests, and one more at each
    /// end. Offsets start at the current [`Self::position`], as in
    /// [`Self::visible`].
    pub fn on_the_way(&self) -> impl Iterator<Item = Visible> + '_ {
        let half = real(slot_of(self.rows)) / 2.0 + 1.0;
        let to = match self.motion {
            Motion::Settle { slot, .. } => real(slot),
            Motion::Rest | Motion::Press(_) | Motion::Scroll { .. } => self.position,
        };
        let (first, last) = (self.position.min(to) - half, self.position.max(to) + half);
        self.between(first, last)
    }

    fn between(&self, first: f64, last: f64) -> impl Iterator<Item = Visible> + '_ {
        (floor(first.ceil())..=floor(last))
            .filter(|slot| self.has(*slot))
            .map(|slot| Visible {
                index: self.option(slot),
                offset: narrow(real(slot) - self.position),
            })
    }

    pub fn dragging(&self) -> bool {
        matches!(&self.motion, Motion::Press(press) if press.dragging)
    }

    /// Whether the wheel turns by itself and needs a `Tick` each frame.
    pub fn moving(&self) -> bool {
        matches!(self.motion, Motion::Settle { .. })
    }

    /// When to send `Tick` after the last `Wheel`.
    pub fn wake_at(&self) -> Option<Ms> {
        match self.motion {
            Motion::Scroll { until } => Some(until),
            Motion::Rest | Motion::Press(_) | Motion::Settle { .. } => None,
        }
    }

    pub fn on(&mut self, input: Input, now: Ms) -> Vec<Effect> {
        self.on_if(input, now, |_| true)
    }

    /// Apply an input. An option that `accept` refuses passes the center without
    /// being selected, and the wheel turns back to the one that is.
    pub fn on_if(
        &mut self,
        input: Input,
        now: Ms,
        mut accept: impl FnMut(usize) -> bool,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.enabled.is_empty() {
            return effects;
        }
        self.advance(now);
        let accept: Accept = &mut accept;
        match input {
            Input::Down { at } => self.down(at, now),
            Input::Move { at } => {
                if self.pull(at, now) {
                    self.pass(accept, &mut effects);
                }
            }
            Input::Up => self.up(now, accept, &mut effects),
            Input::Cancel => {
                let before = match &self.motion {
                    Motion::Press(press) => Some(press.before),
                    Motion::Scroll { .. } => Some(self.committed),
                    Motion::Rest | Motion::Settle { .. } => None,
                };
                if let Some(before) = before {
                    self.select(slot_of(before), accept, &mut effects);
                    self.settle(self.nearest_copy(self.selected), 0.0, now);
                }
            }
            Input::Wheel { delta } => {
                if !matches!(self.motion, Motion::Press(_)) && delta.is_finite() && delta != 0.0 {
                    self.position = self.bound(self.position + f64::from(delta / self.row));
                    let until = now.after(QUIET);
                    self.motion = Motion::Scroll { until };
                    self.pass(accept, &mut effects);
                }
            }
            Input::Step(by) => self.go(Some(self.step(by)), now, accept, &mut effects),
            Input::Key(nav) => self.go(self.nav(nav), now, accept, &mut effects),
            Input::Pick(index) => {
                let slot = self.is_enabled(index).then(|| self.nearest_copy(index));
                self.go(slot, now, accept, &mut effects);
            }
            Input::Tick => {
                if matches!(self.motion, Motion::Scroll { until } if now >= until) {
                    self.land(self.position, 0.0, now, accept, &mut effects);
                }
            }
        }
        if self.motion == Motion::Rest && self.selected != self.committed {
            self.committed = self.selected;
            effects.push(Effect::Commit(self.selected));
        }
        effects
    }

    fn count(&self) -> i64 {
        slot_of(self.enabled.len())
    }

    fn goes_around(&self) -> bool {
        self.loops && self.enabled.len() > self.rows
    }

    fn has(&self, slot: i64) -> bool {
        !self.enabled.is_empty() && (self.goes_around() || (0..self.count()).contains(&slot))
    }

    fn option(&self, slot: i64) -> usize {
        usize::try_from(slot.rem_euclid(self.count().max(1))).unwrap_or(0)
    }

    fn can_rest(&self, slot: i64) -> bool {
        self.has(slot) && self.is_enabled(self.option(slot))
    }

    /// Keep a position on a wheel that has ends.
    fn bound(&self, position: f64) -> f64 {
        if self.goes_around() {
            position
        } else {
            position.clamp(0.0, real(self.count() - 1).max(0.0))
        }
    }

    fn reach(&self) -> f32 {
        self.row * narrow(real(slot_of(self.rows)))
    }

    /// Resist a drag past the ends.
    fn band(&self, raw: f64) -> f64 {
        let bound = self.bound(raw);
        let over = narrow((raw - bound).abs()) * self.row;
        bound + f64::from(rubber_band(over, self.reach()) / self.row).copysign(raw - bound)
    }

    fn unband(&self, shown: f64) -> f64 {
        let bound = self.bound(shown);
        let over = narrow((shown - bound).abs()) * self.row;
        bound + f64::from(unresist(over, self.reach(), 0.55) / self.row).copysign(shown - bound)
    }

    /// The slot for an option that is closest to the center.
    fn nearest_copy(&self, index: usize) -> i64 {
        let slot = slot_of(index);
        if !self.goes_around() {
            return slot;
        }
        let count = self.count();
        slot + floor(((self.position - real(slot)) / real(count)).round()) * count
    }

    /// The enabled slot nearest to a position.
    fn near_enabled(&self, position: f64) -> Option<i64> {
        let start = floor(self.bound(position).round());
        let lean = if position >= real(start) { 1 } else { -1 };
        (0..self.count())
            .flat_map(|by| [start + by * lean, start - by * lean])
            .find(|slot| self.can_rest(*slot))
    }

    /// Where the wheel is, or is going.
    fn aim(&self) -> i64 {
        match self.motion {
            Motion::Settle { slot, .. } => slot,
            Motion::Rest | Motion::Press(_) | Motion::Scroll { .. } => {
                self.nearest_copy(self.selected)
            }
        }
    }

    fn step(&self, by: isize) -> i64 {
        let way = i64::try_from(by.signum()).unwrap_or(0);
        let mut at = self.aim();
        for _ in 0..by.unsigned_abs().min(self.enabled.len()) {
            let mut ahead = (1..=self.count()).map(|n| at + n * way);
            let Some(next) = ahead.find(|slot| self.can_rest(*slot)) else {
                break;
            };
            at = next;
        }
        at
    }

    fn nav(&self, nav: Nav) -> Option<i64> {
        let page = slot_of(self.rows - 1).max(1);
        let mut ends = (0..self.enabled.len()).filter(|index| self.enabled[*index]);
        match nav {
            Nav::Next => Some(self.step(1)),
            Nav::Previous => Some(self.step(-1)),
            Nav::First => ends.next().map(|index| self.nearest_copy(index)),
            Nav::Last => ends.next_back().map(|index| self.nearest_copy(index)),
            Nav::PageDown => self.near_enabled(real(self.aim() + page)),
            Nav::PageUp => self.near_enabled(real(self.aim() - page)),
            Nav::NextGroup | Nav::PreviousGroup => None,
        }
    }

    /// Bring the position up to date with a wheel that turns by itself.
    fn advance(&mut self, now: Ms) {
        let Motion::Settle {
            slot,
            spring,
            since,
            ..
        } = self.motion
        else {
            return;
        };
        let (away, speed) = spring.sample(now.since(since).as_secs() * 1000.0);
        self.position = real(slot) + away;
        if away.abs() < NEAR && (speed * 100.0).abs() < NEAR {
            self.rest(slot);
        }
    }

    fn rest(&mut self, slot: i64) {
        self.position = real(slot_of(self.option(slot)));
        self.motion = Motion::Rest;
    }

    fn down(&mut self, at: f32, now: Ms) {
        if matches!(self.motion, Motion::Press(_)) || !at.is_finite() {
            return;
        }
        let mut speed = VelocityTracker::new();
        speed.add(now, at);
        self.motion = Motion::Press(Press {
            origin: at,
            from: self.unband(self.position),
            before: self.selected,
            caught: self.motion != Motion::Rest,
            dragging: false,
            speed,
        });
    }

    fn pull(&mut self, at: f32, now: Ms) -> bool {
        let Motion::Press(press) = &mut self.motion else {
            return false;
        };
        if !at.is_finite() {
            return false;
        }
        press.dragging |= (at - press.origin).abs() >= SLOP;
        if !press.dragging {
            return false;
        }
        press.speed.add(now, at);
        let raw = press.from - f64::from((at - press.origin) / self.row);
        self.position = self.band(raw);
        true
    }

    fn up(&mut self, now: Ms, accept: Accept, effects: &mut Vec<Effect>) {
        let Motion::Press(press) = &self.motion else {
            return;
        };
        if press.dragging {
            let speed = -press.speed.velocity(now) / self.row;
            let travel = project_distance(speed, RATE).unwrap_or(0.0);
            let to = self.position + f64::from(travel);
            self.land(to, f64::from(speed), now, accept, effects);
        } else if press.caught {
            self.land(self.position, 0.0, now, accept, effects);
        } else {
            let pressed = floor((self.position + f64::from(press.origin / self.row)).round());
            let slot = self.can_rest(pressed).then_some(pressed);
            self.motion = Motion::Rest;
            self.go(slot, now, accept, effects);
        }
    }

    /// Select what is at the center as the wheel turns under a hand.
    fn pass(&mut self, accept: Accept, effects: &mut Vec<Effect>) {
        let slot = floor(self.bound(self.position).round());
        if self.can_rest(slot) {
            self.select(slot, accept, effects);
        }
    }

    fn select(&mut self, slot: i64, accept: Accept, effects: &mut Vec<Effect>) -> bool {
        let index = self.option(slot);
        if index == self.selected {
            return true;
        }
        let accepted = accept(index);
        if accepted {
            self.selected = index;
            effects.push(Effect::Select(index));
        }
        accepted
    }

    /// Come to rest near a position after a hand let go.
    fn land(
        &mut self,
        position: f64,
        speed: f64,
        now: Ms,
        accept: Accept,
        effects: &mut Vec<Effect>,
    ) {
        let near = self.near_enabled(position);
        let taken = near.filter(|slot| self.select(*slot, accept, effects));
        let slot = taken.unwrap_or_else(|| self.nearest_copy(self.selected));
        self.settle(slot, speed, now);
    }

    fn go(&mut self, slot: Option<i64>, now: Ms, accept: Accept, effects: &mut Vec<Effect>) {
        if let Some(slot) = slot
            && !matches!(self.motion, Motion::Press(_))
            && self.select(slot, accept, effects)
        {
            self.settle(slot, 0.0, now);
        }
    }

    /// Turn to a slot, starting at `speed` options per millisecond.
    fn settle(&mut self, slot: i64, speed: f64, now: Ms) {
        let away = self.position - real(slot);
        if !self.animated || (away.abs() < NEAR && speed == 0.0) {
            self.rest(slot);
            return;
        }
        // At this rate the wheel slows down evenly all the way from its speed.
        let coast = if speed * away < 0.0 {
            TAU * (away / speed).abs() / 1000.0
        } else {
            0.0
        };
        let response = coast.clamp(RESPONSE, LONGEST);
        // Faster than this, it would swing out past its place by half an option.
        let limit = TAU / (response * 1000.0) * (away.abs() + 1.0);
        let speed = speed.clamp(-limit, limit);
        match Spring::new(response, 1.0, away, speed) {
            Some(spring) => {
                let since = now;
                self.motion = Motion::Settle {
                    slot,
                    spring,
                    since,
                    speed,
                    response,
                };
            }
            None => self.rest(slot),
        }
    }
}

type Accept<'a> = &'a mut dyn FnMut(usize) -> bool;

fn slot_of(index: usize) -> i64 {
    i64::try_from(index).unwrap_or(i64::MAX)
}

#[expect(clippy::cast_precision_loss, reason = "a count of options")]
fn real(slot: i64) -> f64 {
    slot as f64
}

#[expect(clippy::cast_possible_truncation, reason = "saturates past any wheel")]
fn floor(position: f64) -> i64 {
    position.floor() as i64
}

#[expect(clippy::cast_possible_truncation, reason = "a distance on screen")]
fn narrow(value: f64) -> f32 {
    value as f32
}
