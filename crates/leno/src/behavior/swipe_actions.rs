// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/swipe-actions.md")]

#[cfg(test)]
mod tests;

use crate::{
    Ms, Point,
    util::{gesture::rubber_band, velocity::VelocityTracker},
};

const SLOP: f32 = 8.0;
const FLICK: f32 = 0.3;
/// The share of the row a full swipe covers.
pub const FULL_SWIPE: f32 = 0.6;
/// How far past its tray a full swipe goes at least, so that a wide tray can
/// open without running anything.
const CLEARANCE: f32 = 40.0;
/// Trackpads that do not say when the fingers lift are done after this long
/// without moving.
pub const QUIET: Ms = Ms(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tray {
    pub width: f32,
    pub actions: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    pub width: f32,
    pub start: Tray,
    pub end: Tray,
    pub rtl: bool,
    pub disabled: bool,
    pub full_swipe: Option<f32>,
}

impl Row {
    fn tray(self, side: Side) -> Tray {
        match side {
            Side::Start => self.start,
            Side::End => self.end,
        }
    }

    fn sign(self, side: Side) -> f32 {
        if (side == Side::End) == self.rtl {
            1.0
        } else {
            -1.0
        }
    }

    fn side(self, x: f32) -> Side {
        if (x > 0.0) == self.rtl {
            Side::End
        } else {
            Side::Start
        }
    }

    fn draft(self, raw: f32) -> Draft {
        let side = self.side(raw);
        let room = self.tray(side).width.max(0.0);
        let width = self.width.max(1.0);
        let threshold = self.full_swipe.filter(|f| room > 0.0 && f.is_finite());
        let limit = if threshold.is_some() { width } else { room };
        let distance = raw.abs();
        let offset = distance.min(limit) + rubber_band(distance - limit, width);
        Draft {
            offset: offset.copysign(raw),
            side,
            full: threshold.is_some_and(|f| distance / width >= f && distance >= room + CLEARANCE),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub side: Side,
    pub offset: f32,
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open<K> {
    pub key: K,
    pub side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Row,
    Action(Side, usize),
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Waiting,
    Scroll,
    Swiping,
}

#[derive(Clone, Debug, PartialEq)]
struct Press<K> {
    key: K,
    from: f32,
    origin: Point,
    row: Row,
    draft: Option<Draft>,
    velocity: VelocityTracker,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwipeActions<K> {
    open: Option<Open<K>>,
    press: Option<Press<K>>,
}

impl<K> Default for SwipeActions<K> {
    fn default() -> Self {
        Self {
            open: None,
            press: None,
        }
    }
}

impl<K: PartialEq> SwipeActions<K> {
    pub fn open(&self) -> Option<&Open<K>> {
        self.open.as_ref()
    }

    pub fn side(&self, key: &K) -> Option<Side> {
        self.open().filter(|o| &o.key == key).map(|o| o.side)
    }

    /// The row under the hand, even before it moves.
    pub fn pressed(&self) -> Option<&K> {
        self.press.as_ref().map(|press| &press.key)
    }

    pub fn draft(&self, key: &K) -> Option<Draft> {
        self.press.as_ref().filter(|p| &p.key == key)?.draft
    }

    pub fn offset(&self, key: &K, row: Row) -> f32 {
        if let Some(draft) = self.draft(key) {
            return draft.offset;
        }
        self.side(key)
            .map_or(0.0, |side| row.sign(side) * row.tray(side).width)
    }

    pub fn show(&mut self, key: K, row: Row, side: Side) -> bool {
        if row.disabled || row.tray(side).width <= 0.0 {
            return false;
        }
        self.press = None;
        self.open = Some(Open { key, side });
        true
    }

    /// What a button that reveals the actions does: the end tray, then the
    /// start tray, then closed. Returns the side it opened.
    pub fn cycle(&mut self, key: K, row: Row) -> Option<Side> {
        let sides: &[Side] = match self.side(&key) {
            None => &[Side::End, Side::Start],
            Some(Side::End) => &[Side::Start],
            Some(Side::Start) => &[],
        };
        let side = sides.iter().copied().find(|s| row.tray(*s).width > 0.0);
        if let Some(side) = side {
            return self.show(key, row, side).then_some(side);
        }
        self.close();
        None
    }

    /// How fast a swipe moves right now, in pixels a millisecond. Read it before
    /// [`finish`](Self::finish), so the row settles at the speed of the hand.
    pub fn velocity(&self, now: Ms) -> f32 {
        self.press
            .as_ref()
            .filter(|press| press.draft.is_some())
            .map_or(0.0, |press| press.velocity.velocity(now))
    }

    pub fn close(&mut self) -> Option<Open<K>> {
        let closed = self.open.take()?;
        self.press = None;
        Some(closed)
    }

    pub fn outside(&mut self, target: Option<&K>) -> bool {
        self.press.is_none()
            && self.open().is_some_and(|o| target != Some(&o.key))
            && self.close().is_some()
    }

    pub fn begin(&mut self, key: K, row: Row, at: Point, now: Ms) -> bool {
        if self.press.is_some() {
            return false;
        }
        self.outside(Some(&key));
        if row.disabled || (row.start.width <= 0.0 && row.end.width <= 0.0) {
            return false;
        }
        let from = self.offset(&key, row);
        let mut velocity = VelocityTracker::new();
        velocity.add(now, at[0]);
        self.press = Some(Press {
            key,
            row,
            from,
            origin: at,
            velocity,
            draft: None,
        });
        true
    }

    pub fn update(&mut self, at: Point, now: Ms) -> Motion {
        let Some(press) = &mut self.press else {
            return Motion::Scroll;
        };
        let dx = at[0] - press.origin[0];
        let dy = at[1] - press.origin[1];
        if press.draft.is_none() {
            if dx.hypot(dy) < SLOP {
                return Motion::Waiting;
            }
            if dy.abs() >= dx.abs() {
                self.press = None;
                return Motion::Scroll;
            }
        }
        press.velocity.add(now, at[0]);
        press.draft = Some(press.row.draft(press.from + dx));
        Motion::Swiping
    }

    /// Drop a swipe and put its row back to where it was, such as on Escape.
    /// Returns whether a row had moved.
    pub fn cancel(&mut self) -> bool {
        self.press.take().is_some_and(|press| press.draft.is_some())
    }

    pub fn disable(&mut self, key: &K) {
        if self.side(key).is_some() {
            self.open = None;
        }
        if self.press.as_ref().is_some_and(|press| &press.key == key) {
            self.press = None;
        }
    }

    pub fn finish(&mut self, now: Ms, canceled: bool, run: impl FnOnce(&K, Side) -> bool) -> bool {
        let Some(press) = self.press.take() else {
            return false;
        };
        let Some(Draft { offset, side, full }) = press.draft else {
            if !canceled && press.from != 0.0 {
                self.open = None;
            }
            return false;
        };
        if !canceled && full && run(&press.key, side) {
            self.open = None;
            return true;
        }
        let room = press.row.tray(side).width;
        let speed = if canceled {
            0.0
        } else {
            press.velocity.velocity(now)
        };
        let opening = if speed.abs() >= FLICK {
            speed.is_sign_positive() == offset.is_sign_positive()
        } else {
            offset.abs() >= room * 0.5
        };
        self.open = (opening && room > 0.0 && offset != 0.0).then_some(Open {
            key: press.key,
            side,
        });
        false
    }

    pub fn key(&mut self, key: K, row: Row, input: Key, action: Option<usize>) -> Option<Focus> {
        let shown = self.side(&key);
        let right = match input {
            Key::Right => true,
            Key::Left => false,
            Key::Escape => {
                shown?;
                self.close();
                return Some(Focus::Row);
            }
        };
        let target = row.side(if right { 1.0 } else { -1.0 });
        let Some(side) = shown else {
            if !self.show(key, row, target) {
                return None;
            }
            return Some(if row.tray(target).actions > 0 {
                Focus::Action(target, 0)
            } else {
                Focus::Stay
            });
        };
        let toward = target == side;
        let next = match action {
            Some(i) if right == row.rtl => i.checked_sub(1),
            Some(i) => i.checked_add(1),
            None => (!toward).then_some(0),
        };
        if let Some(index) = next.filter(|n| *n < row.tray(side).actions) {
            Some(Focus::Action(side, index))
        } else if toward {
            self.close();
            Some(Focus::Row)
        } else {
            Some(Focus::Stay)
        }
    }
}
