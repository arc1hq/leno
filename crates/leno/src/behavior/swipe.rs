// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/swipe.md")]

use crate::util::velocity::Velocity;
use crate::{Ms, Point, Side};

pub const SLOP: f32 = 4.0;
pub const DISMISS: f32 = 40.0;
pub const REVERSE: f32 = 10.0;
pub const FLICK: f32 = 500.0;
pub const NEAREST: f32 = 10.0;
pub const ABANDONED: Ms = Ms(800);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl From<Side> for Direction {
    fn from(side: Side) -> Direction {
        match side {
            Side::Top => Direction::Up,
            Side::Bottom => Direction::Down,
            Side::Left => Direction::Left,
            Side::Right => Direction::Right,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn of(at: Point) -> Axis {
        if at[0].abs() > at[1].abs() {
            Axis::X
        } else {
            Axis::Y
        }
    }

    fn pick(self, at: Point) -> f32 {
        match self {
            Axis::X => at[0],
            Axis::Y => at[1],
        }
    }

    fn put(self, d: f32) -> Point {
        match self {
            Axis::X => [d, 0.0],
            Axis::Y => [0.0, d],
        }
    }
}

impl Direction {
    fn axis(self) -> Axis {
        match self {
            Direction::Up | Direction::Down => Axis::Y,
            Direction::Left | Direction::Right => Axis::X,
        }
    }

    fn sign(self) -> f32 {
        match self {
            Direction::Up | Direction::Left => -1.0,
            Direction::Down | Direction::Right => 1.0,
        }
    }

    fn toward(axis: Axis, d: f32) -> Direction {
        match (axis, d < 0.0) {
            (Axis::X, true) => Direction::Left,
            (Axis::X, false) => Direction::Right,
            (Axis::Y, true) => Direction::Up,
            (Axis::Y, false) => Direction::Down,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wheel {
    Began,
    Moved,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Down {
        now: Ms,
    },
    Move {
        dx: f32,
        dy: f32,
        now: Ms,
    },
    Up {
        now: Ms,
    },
    Cancel,
    Wheel {
        dx: f32,
        dy: f32,
        phase: Wheel,
        now: Ms,
    },
    Wake {
        now: Ms,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    pub travel: f32,
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    Dismissed(Direction, Throw),
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Pointer,
    Fingers,
}

impl Hand {
    fn slop(self) -> f32 {
        match self {
            Hand::Pointer => SLOP,
            Hand::Fingers => f32::MIN_POSITIVE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Turn {
    Ahead { peak: f32 },
    Back { low: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Along {
    axis: Axis,
    d: f32,
    committed: Option<(Direction, Turn)>,
    speed: Velocity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    Pressed { hand: Hand, at: Ms, speed: Velocity },
    Along { hand: Hand, at: Ms, along: Along },
    Across { hand: Hand, at: Ms },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swipe {
    directions: Vec<Direction>,
    threshold: f32,
    extent: f32,
    raw: Point,
    phase: Phase,
}

impl Swipe {
    pub fn new(directions: &[Direction]) -> Swipe {
        Swipe {
            directions: directions.to_vec(),
            threshold: DISMISS,
            extent: 0.0,
            raw: [0.0, 0.0],
            phase: Phase::Idle,
        }
    }

    #[must_use]
    pub fn threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }

    #[must_use]
    pub fn extent(mut self, extent: f32) -> Self {
        self.extent = extent;
        self.threshold = (extent / 2.0).max(NEAREST);
        self
    }

    fn allows(&self, direction: Direction) -> bool {
        self.directions.contains(&direction)
    }

    fn both_ways(&self, axis: Axis) -> bool {
        self.allows(Direction::toward(axis, -1.0)) && self.allows(Direction::toward(axis, 1.0))
    }

    fn on_axis(&self, axis: Axis) -> bool {
        self.directions.iter().any(|d| d.axis() == axis)
    }

    pub fn on(&mut self, input: Input) -> Option<Release> {
        match input {
            Input::Down { now } => {
                self.press(Hand::Pointer, now);
                None
            }
            Input::Move { dx, dy, now } => {
                if self.hand() == Some(Hand::Pointer) {
                    self.moved([dx, dy], now);
                }
                None
            }
            Input::Up { now } => match self.hand() {
                Some(Hand::Pointer) => Some(self.release(now)),
                Some(Hand::Fingers) | None => None,
            },
            Input::Cancel => {
                self.hand()?;
                self.rest();
                Some(Release::Back)
            }
            Input::Wheel { dx, dy, phase, now } => self.wheel([dx, dy], phase, now),
            Input::Wake { now } => match (self.hand(), self.wake_at()) {
                (Some(Hand::Fingers), Some(due)) if now >= due => Some(self.release(now)),
                (Some(Hand::Fingers | Hand::Pointer) | None, _) => None,
            },
        }
    }

    fn wheel(&mut self, by: Point, phase: Wheel, now: Ms) -> Option<Release> {
        match (phase, self.hand()) {
            (Wheel::Began, Some(Hand::Fingers) | None) => {
                self.press(Hand::Fingers, now);
                self.moved(by, now);
                None
            }
            (Wheel::Moved, Some(Hand::Fingers)) => {
                self.moved([self.raw[0] + by[0], self.raw[1] + by[1]], now);
                None
            }
            (Wheel::Ended, Some(Hand::Fingers)) => Some(self.release(now)),
            (Wheel::Began, Some(Hand::Pointer))
            | (Wheel::Moved | Wheel::Ended, Some(Hand::Pointer) | None) => None,
        }
    }

    fn hand(&self) -> Option<Hand> {
        match self.phase {
            Phase::Idle => None,
            Phase::Pressed { hand, .. }
            | Phase::Along { hand, .. }
            | Phase::Across { hand, .. } => Some(hand),
        }
    }

    fn press(&mut self, hand: Hand, now: Ms) {
        self.raw = [0.0, 0.0];
        self.phase = Phase::Pressed {
            hand,
            at: now,
            speed: Velocity::start(now, 0.0),
        };
    }

    fn rest(&mut self) {
        self.raw = [0.0, 0.0];
        self.phase = Phase::Idle;
    }

    fn moved(&mut self, raw: Point, now: Ms) {
        self.raw = raw;
        self.phase = match self.phase {
            Phase::Pressed { hand, .. } if raw[0].abs().max(raw[1].abs()) < hand.slop() => {
                Phase::Pressed {
                    hand,
                    at: now,
                    speed: Velocity::start(now, 0.0),
                }
            }
            Phase::Pressed { hand, speed, .. } => {
                let axis = Axis::of(raw);
                if self.on_axis(axis) {
                    let mut along = Along {
                        axis,
                        d: 0.0,
                        committed: None,
                        speed,
                    };
                    self.follow(&mut along, raw, now);
                    Phase::Along {
                        hand,
                        at: now,
                        along,
                    }
                } else {
                    Phase::Across { hand, at: now }
                }
            }
            Phase::Along {
                hand, mut along, ..
            } => {
                self.follow(&mut along, raw, now);
                Phase::Along {
                    hand,
                    at: now,
                    along,
                }
            }
            Phase::Across { hand, .. } => Phase::Across { hand, at: now },
            Phase::Idle => Phase::Idle,
        };
    }

    fn follow(&self, along: &mut Along, raw: Point, now: Ms) {
        let d = along.axis.pick(raw);
        along.d = d;
        along.speed.push(now, d);
        let toward = Direction::toward(along.axis, d);
        if along.committed.is_none() && d != 0.0 && self.allows(toward) {
            along.committed = Some((
                toward,
                Turn::Ahead {
                    peak: d * toward.sign(),
                },
            ));
        }
        if self.both_ways(along.axis) {
            return;
        }
        let Some((direction, turn)) = along.committed else {
            return;
        };
        let p = d * direction.sign();
        let turn = match turn {
            Turn::Ahead { peak } if peak.max(p) - p >= REVERSE => Turn::Back { low: p },
            Turn::Ahead { peak } => Turn::Ahead { peak: peak.max(p) },
            Turn::Back { low } if p - low.min(p) > DISMISS => Turn::Ahead { peak: p },
            Turn::Back { low } => Turn::Back { low: low.min(p) },
        };
        along.committed = Some((direction, turn));
    }

    fn release(&mut self, now: Ms) -> Release {
        let release = match self.phase {
            Phase::Along { along, .. } => self.decide(&along, now),
            Phase::Idle | Phase::Pressed { .. } | Phase::Across { .. } => Release::Back,
        };
        self.rest();
        release
    }

    fn decide(&self, along: &Along, now: Ms) -> Release {
        if matches!(along.committed, Some((_, Turn::Back { .. }))) {
            return Release::Back;
        }
        let toward = Direction::toward(along.axis, along.d);
        if !self.allows(toward) {
            return Release::Back;
        }
        let travel = along.d * toward.sign();
        let speed = along.speed.speed(now) * toward.sign();
        if travel > self.threshold || (travel > 0.0 && speed >= FLICK) {
            Release::Dismissed(toward, Throw { travel, speed })
        } else {
            Release::Back
        }
    }

    pub fn wake_at(&self) -> Option<Ms> {
        match self.phase {
            Phase::Idle => None,
            Phase::Pressed { hand, at, .. }
            | Phase::Along { hand, at, .. }
            | Phase::Across { hand, at } => (hand == Hand::Fingers).then(|| at.after(ABANDONED)),
        }
    }

    pub fn taking(&self) -> bool {
        matches!(self.phase, Phase::Along { .. })
    }

    fn shown(&self) -> Option<(Axis, f32)> {
        let Phase::Along { along, .. } = self.phase else {
            return None;
        };
        let d = along.d;
        let shown = if self.allows(Direction::toward(along.axis, d)) {
            d
        } else {
            d.signum() * d.abs().sqrt()
        };
        Some((along.axis, shown))
    }

    pub fn offset(&self) -> Point {
        self.shown()
            .map_or([0.0, 0.0], |(axis, shown)| axis.put(shown))
    }

    pub fn progress(&self) -> f32 {
        let Some((axis, shown)) = self.shown() else {
            return 0.0;
        };
        if self.extent <= 0.0 {
            return 0.0;
        }
        let toward = Direction::toward(axis, shown);
        if !self.allows(toward) {
            return 0.0;
        }
        (shown * toward.sign() / self.extent).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests;
