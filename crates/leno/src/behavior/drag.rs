// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/drag.md")]

use crate::Point;

pub const THRESHOLD: f32 = 3.0;

pub fn threshold(from: Point, to: Point, distance: f32) -> bool {
    (from[0] - to[0]).abs() >= distance || (from[1] - to[1]).abs() >= distance
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub at: Point,
    pub movement: Point,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Capture,
    Start,
    RequestLock,
    Frame,
    Move(Sample),
    Release,
    Unlock,
    SuppressClick,
    End { at: Point, cancelled: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    pub threshold: f32,
    pub lock_mouse: bool,
    pub cancel_on_escape: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Waiting,
    Active,
    Ended,
}

#[derive(Clone, Debug)]
pub struct Drag {
    pointer: u64,
    origin: Point,
    last: Point,
    options: Options,
    pending: Option<Sample>,
    phase: Phase,
    dragged: bool,
    locked: bool,
}

impl Drag {
    pub fn begin(pointer: u64, origin: Point, options: Options) -> (Self, Vec<Effect>) {
        let started = options.threshold <= 0.0;
        let effects = if started {
            vec![Effect::Capture, Effect::Start]
        } else {
            Vec::new()
        };
        (
            Self {
                pointer,
                origin,
                last: origin,
                options,
                pending: None,
                phase: if started {
                    Phase::Active
                } else {
                    Phase::Waiting
                },
                dragged: false,
                locked: false,
            },
            effects,
        )
    }

    pub fn update(&mut self, pointer: u64, at: Point, locked_delta: Option<Point>) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.phase == Phase::Ended || self.pointer != pointer {
            return effects;
        }
        if self.phase == Phase::Waiting {
            if !threshold(self.origin, at, self.options.threshold) {
                return effects;
            }
            self.phase = Phase::Active;
            effects.extend([Effect::Start, Effect::Capture]);
        }
        if !self.dragged && threshold(self.origin, at, THRESHOLD) {
            self.dragged = true;
            if self.options.lock_mouse {
                effects.push(Effect::RequestLock);
            }
        }
        self.locked = locked_delta.is_some();
        let delta = locked_delta.unwrap_or([at[0] - self.last[0], at[1] - self.last[1]]);
        self.last = at;
        let sample = self.pending.get_or_insert_with(|| {
            effects.push(Effect::Frame);
            Sample {
                at,
                movement: [0.0; 2],
                locked: false,
            }
        });
        sample.at = at;
        sample.locked = self.locked;
        sample.movement[0] += delta[0];
        sample.movement[1] += delta[1];
        effects
    }

    pub fn frame(&mut self) -> Option<Effect> {
        self.pending.take().map(Effect::Move)
    }

    pub fn stop(&mut self) -> Vec<Effect> {
        if self.phase == Phase::Ended {
            return Vec::new();
        }
        let previous = std::mem::replace(&mut self.phase, Phase::Ended);
        self.pending = None;
        let mut effects = Vec::new();
        if previous == Phase::Active {
            effects.push(Effect::Release);
        }
        if self.locked {
            effects.push(Effect::Unlock);
        }
        effects
    }

    pub fn end(&mut self, pointer: u64, at: Point, cancelled: bool) -> Vec<Effect> {
        if self.phase == Phase::Ended || pointer != self.pointer {
            return Vec::new();
        }
        let mut effects: Vec<_> = self.frame().into_iter().collect();
        effects.extend(self.stop());
        if self.dragged && !cancelled {
            effects.push(Effect::SuppressClick);
        }
        effects.push(Effect::End { at, cancelled });
        effects
    }

    pub fn escape(&mut self) -> Vec<Effect> {
        if self.phase != Phase::Active || !self.options.cancel_on_escape {
            return Vec::new();
        }
        let mut effects = self.cancel();
        if self.dragged {
            effects.insert(0, Effect::SuppressClick);
        }
        effects
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        self.end(self.pointer, self.last, true)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    bounds: crate::Rect,
    origin: Point,
}

impl Preview {
    pub fn new(bounds: crate::Rect, origin: Point) -> Self {
        Self { bounds, origin }
    }

    pub fn at(self, [x, y]: Point) -> crate::Rect {
        let [left, top, w, h] = self.bounds;
        [left + x - self.origin[0], top + y - self.origin[1], w, h]
    }
}

#[cfg(test)]
mod tests;
