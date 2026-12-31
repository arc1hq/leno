// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/group.md")]

use crate::Ms;

pub const TIMEOUT: Ms = Ms(400);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group<T> {
    open: Option<T>,
    closed_at: Option<Ms>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Join<T> {
    pub instant: bool,
    pub replaces: Option<T>,
}

impl<T> Default for Group<T> {
    fn default() -> Group<T> {
        Group {
            open: None,
            closed_at: None,
        }
    }
}

impl<T: Clone + PartialEq> Group<T> {
    pub fn new() -> Group<T> {
        Group::default()
    }

    pub fn open_member(&self) -> Option<&T> {
        self.open.as_ref()
    }

    pub fn instant(&self, now: Ms) -> bool {
        self.open.is_some() || self.closed_at.is_some_and(|at| now.since(at) < TIMEOUT)
    }

    pub fn delay(&self, now: Ms, delay: Ms) -> Ms {
        if self.instant(now) { Ms::ZERO } else { delay }
    }

    pub fn open(&mut self, member: T, now: Ms) -> Join<T> {
        let instant = self.instant(now);
        let replaces = self.open.take().filter(|open| *open != member);
        self.open = Some(member);
        self.closed_at = None;
        Join { instant, replaces }
    }

    pub fn close(&mut self, member: &T, now: Ms) {
        if self.open.as_ref() == Some(member) {
            self.open = None;
            self.closed_at = Some(now);
        }
    }
}

#[cfg(test)]
mod tests;
