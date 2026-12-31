// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/roving-focus.md")]

#[cfg(test)]
mod tests;

use crate::behavior::collection::Collection;

pub const PAGE: usize = 8;

/// Whether navigating to a tab selects it or waits for explicit activation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Activation {
    #[default]
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Next,
    Previous,
    First,
    Last,
    PageDown,
    PageUp,
    NextGroup,
    PreviousGroup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    One(Orientation),
    Both,
}

impl From<Orientation> for Axis {
    fn from(orientation: Orientation) -> Axis {
        Axis::One(orientation)
    }
}

impl Axis {
    pub fn nav(self, arrow: Arrow) -> Option<Nav> {
        match (self, arrow) {
            (Axis::One(orientation), arrow) => Nav::arrow(arrow, orientation),
            (Axis::Both, Arrow::Left | Arrow::Up) => Some(Nav::Previous),
            (Axis::Both, Arrow::Right | Arrow::Down) => Some(Nav::Next),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

impl Nav {
    pub fn arrow(arrow: Arrow, orientation: Orientation) -> Option<Nav> {
        match (orientation, arrow) {
            (Orientation::Horizontal, Arrow::Left) | (Orientation::Vertical, Arrow::Up) => {
                Some(Nav::Previous)
            }
            (Orientation::Horizontal, Arrow::Right) | (Orientation::Vertical, Arrow::Down) => {
                Some(Nav::Next)
            }
            (Orientation::Horizontal, Arrow::Up | Arrow::Down)
            | (Orientation::Vertical, Arrow::Left | Arrow::Right) => None,
        }
    }

    fn forward(self) -> bool {
        match self {
            Nav::Next | Nav::Last | Nav::PageDown | Nav::NextGroup => true,
            Nav::Previous | Nav::First | Nav::PageUp | Nav::PreviousGroup => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rove {
    pub looping: bool,
    pub page: usize,
}

impl Default for Rove {
    fn default() -> Self {
        Self {
            looping: true,
            page: PAGE,
        }
    }
}

pub fn step<K>(rows: &Collection<'_, K>, at: Option<usize>, nav: Nav, rove: Rove) -> Option<usize> {
    let count = rows.len();
    let can = |at: &usize| rows.reachable(*at);
    match nav {
        Nav::First => return rows.first(),
        Nav::Last => return rows.last(),
        Nav::Next
        | Nav::Previous
        | Nav::PageDown
        | Nav::PageUp
        | Nav::NextGroup
        | Nav::PreviousGroup => {}
    }
    let Some(at) = at.filter(|at| *at < count) else {
        return if nav.forward() {
            rows.first()
        } else {
            rows.last()
        };
    };
    let wrap = |range| if rove.looping { range } else { 0..0 };
    match nav {
        Nav::Next => (at + 1..count).chain(wrap(0..at)).find(can),
        Nav::Previous => (0..at).rev().chain(wrap(at + 1..count).rev()).find(can),
        Nav::PageDown => {
            let to = at.saturating_add(rove.page.max(1)).min(count - 1);
            (at + 1..=to).rev().chain(to + 1..count).find(can)
        }
        Nav::PageUp => {
            let to = at.saturating_sub(rove.page.max(1));
            (to..at).chain((0..to).rev()).find(can)
        }
        Nav::NextGroup => group(rows, at, true, rove.looping),
        Nav::PreviousGroup => group(rows, at, false, rove.looping),
        Nav::First | Nav::Last => None,
    }
}

fn group<K>(rows: &Collection<'_, K>, at: usize, forward: bool, looping: bool) -> Option<usize> {
    let starts = rows.groups();
    let here = rows.group_of(at);
    let count = starts.len();
    let first_in = |group: usize| {
        let start = starts[group];
        let end = starts.get(group + 1).copied().unwrap_or(rows.len());
        (start..end).find(|at| rows.reachable(*at))
    };
    let wrap = |range| if looping { range } else { 0..0 };
    if forward {
        (here + 1..count).chain(wrap(0..here)).find_map(first_in)
    } else {
        (0..here)
            .rev()
            .chain(wrap(here + 1..count).rev())
            .find_map(first_in)
    }
}

mod focus;
mod keyboard;
pub use focus::{Effect, Item, Move, Options, RovingFocus, Update, roving_stop};
pub use keyboard::{Field, Key, KeyEvent, Modifiers};
