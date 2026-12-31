// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/hover.md")]

pub mod safe;

use crate::behavior::popup::Reason;
use crate::{Ms, Point, Rect, Side};

pub const REST_SLOP: f32 = 2.0;
pub const PATIENT_CLICK: Ms = Ms(500);
pub const LINGER: Ms = Ms(40);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Delays {
    pub open: Ms,
    pub close: Ms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Trigger,
    Popup,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Enter(Part),
    Leave(Part),
    Move(Point),
    Wake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Open,
    Close,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub open: bool,
    pub reason: Reason,
    pub instant: bool,
    pub side: Side,
    pub trigger: Rect,
    pub popup: Rect,
}

impl Seen {
    fn hovered(&self) -> bool {
        self.open && self.reason == Reason::TriggerHover
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Leaving {
    #[default]
    Delay,
    Safe,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hover {
    delays: Delays,
    leaving: Leaving,
    on_trigger: bool,
    on_popup: bool,
    pointer: Option<Point>,
    last: Option<(Point, Ms)>,
    rest: Option<(Option<Point>, Ms)>,
    closing: Option<Ms>,
    linger: Option<Ms>,
    exit: Option<Point>,
    landed: bool,
    opened_at: Option<Ms>,
}

impl Hover {
    pub fn new(delays: Delays) -> Hover {
        Hover {
            delays,
            ..Hover::default()
        }
    }

    #[must_use]
    pub fn safe(mut self) -> Self {
        self.leaving = Leaving::Safe;
        self
    }

    pub fn set_delays(&mut self, delays: Delays) {
        self.delays = delays;
    }

    pub fn wake_at(&self) -> Option<Ms> {
        let rest = self.rest.map(|(_, due)| due);
        [rest, self.closing, self.linger]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn tracking(&self) -> bool {
        self.exit.is_some()
    }

    pub fn over(&self) -> bool {
        self.on_trigger || self.on_popup
    }

    pub fn patient(&self, now: Ms) -> bool {
        self.opened_at
            .is_some_and(|at| now.since(at) < PATIENT_CLICK)
    }

    pub fn closed(&mut self) {
        *self = Self {
            delays: self.delays,
            leaving: self.leaving,
            ..Self::default()
        };
    }

    pub fn on(&mut self, input: Input, now: Ms, seen: Seen) -> Vec<Effect> {
        match input {
            Input::Move(at) => {
                self.pointer = Some(at);
                self.linger = None;
                let last = self.last.replace((at, now));
                self.moved(at, last, now, seen)
            }
            Input::Enter(Part::Trigger) => {
                self.on_trigger = true;
                self.closing = None;
                self.linger = None;
                self.exit = None;
                self.landed = false;
                if seen.open {
                    self.rest = None;
                    self.opened_at = Some(now);
                    return vec![Effect::Open];
                }
                self.arm(now, seen)
            }
            Input::Enter(Part::Popup) => {
                self.on_popup = true;
                self.closing = None;
                self.linger = None;
                self.exit = None;
                self.landed = true;
                Vec::new()
            }
            Input::Leave(Part::Trigger) => {
                self.on_trigger = false;
                self.rest = None;
                self.depart(now, seen)
            }
            Input::Leave(Part::Popup) => {
                self.on_popup = false;
                self.depart(now, seen)
            }
            Input::Wake => self.wake(now, seen),
        }
    }

    fn arm(&mut self, now: Ms, seen: Seen) -> Vec<Effect> {
        if seen.instant || self.delays.open == Ms::ZERO {
            self.rest = None;
            self.opened_at = Some(now);
            return vec![Effect::Open];
        }
        self.rest = Some((self.pointer, now.after(self.delays.open)));
        Vec::new()
    }

    fn moved(&mut self, at: Point, last: Option<(Point, Ms)>, now: Ms, seen: Seen) -> Vec<Effect> {
        if self.on_trigger && !seen.open {
            let settled = match self.rest {
                Some((Some(from), _)) => (at[0] - from[0]).hypot(at[1] - from[1]) < REST_SLOP,
                Some((None, due)) => {
                    self.rest = Some((Some(at), due));
                    true
                }
                None => false,
            };
            return if settled {
                Vec::new()
            } else {
                self.arm(now, seen)
            };
        }
        let Some(from) = self.exit else {
            return Vec::new();
        };
        if !seen.hovered() {
            self.exit = None;
            return Vec::new();
        }
        self.cross(from, at, last, now, seen)
    }

    fn depart(&mut self, now: Ms, seen: Seen) -> Vec<Effect> {
        if !seen.hovered() || self.over() {
            return Vec::new();
        }
        let Some(at) = self
            .pointer
            .filter(|_| self.leaving == Leaving::Safe && seen.popup[2] > 0.0)
        else {
            return self.close_after(now);
        };
        self.exit = Some(at);
        let effects = self.cross(at, at, None, now, seen);
        if self.exit.is_some() && self.linger.is_none() {
            self.linger = Some(now.after(LINGER));
        }
        effects
    }

    fn cross(
        &mut self,
        from: Point,
        at: Point,
        last: Option<(Point, Ms)>,
        now: Ms,
        seen: Seen,
    ) -> Vec<Effect> {
        if safe::within(seen.popup, at) || safe::within(seen.trigger, at) {
            return Vec::new();
        }
        if !self.landed && safe::behind(seen.side, seen.trigger, at) {
            return self.close_after(now);
        }
        if safe::trough(seen.side, seen.trigger, seen.popup, at) {
            return Vec::new();
        }
        if self.landed || last.is_some_and(|last| safe::slow(last, at, now)) {
            return self.close_after(now);
        }
        if safe::toward(seen.side, from, at, seen.popup) {
            self.linger = Some(now.after(LINGER));
            return Vec::new();
        }
        self.close_after(now)
    }

    fn close_after(&mut self, now: Ms) -> Vec<Effect> {
        self.exit = None;
        if self.delays.close == Ms::ZERO {
            self.closed();
            return vec![Effect::Close];
        }
        self.closing = Some(now.after(self.delays.close));
        Vec::new()
    }

    fn wake(&mut self, now: Ms, seen: Seen) -> Vec<Effect> {
        let mut effects = Vec::new();
        if let Some((_, due)) = self.rest
            && due <= now
        {
            self.rest = None;
            if self.on_trigger && !seen.open {
                self.opened_at = Some(now);
                effects.push(Effect::Open);
            }
        }
        if let Some(due) = self.linger
            && due <= now
        {
            self.linger = None;
            if seen.hovered() && !self.over() {
                effects.extend(self.close_after(now));
            }
        }
        if let Some(due) = self.closing
            && due <= now
        {
            self.closing = None;
            if seen.hovered() && !self.over() {
                self.closed();
                effects.push(Effect::Close);
            }
        }
        effects
    }
}

#[cfg(test)]
mod tests;
