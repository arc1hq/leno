// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/grid.md")]

#[cfg(test)]
mod tests;

use crate::behavior::collection::Collection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Ahead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Left,
    Right,
    Up,
    Down,
    RowStart,
    RowEnd,
    First,
    Last,
    Page(Way),
    BigPage(Way),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    To(usize),
    Out(Nav),
}

pub fn step<K>(cells: &Collection<'_, K>, columns: usize, at: usize, nav: Nav) -> Step {
    let columns = columns.max(1);
    let count = cells.len();
    let walk = |by: isize| {
        let mut next = at;
        loop {
            let Some(moved) = next.checked_add_signed(by).filter(|moved| *moved < count) else {
                return Step::Out(nav);
            };
            if cells.reachable(moved) {
                return Step::To(moved);
            }
            next = moved;
        }
    };
    let wide = isize::try_from(columns).unwrap_or(isize::MAX);
    let row = at - at % columns;
    let row_end = row.saturating_add(columns).min(count);
    let stay = |found: Option<usize>| Step::To(found.unwrap_or(at));
    match nav {
        Nav::Left => walk(-1),
        Nav::Right => walk(1),
        Nav::Up => walk(-wide),
        Nav::Down => walk(wide),
        Nav::RowStart => stay((row..row_end).find(|cell| cells.reachable(*cell))),
        Nav::RowEnd => stay((row..row_end).rev().find(|cell| cells.reachable(*cell))),
        Nav::First => stay(cells.first()),
        Nav::Last => stay(cells.last()),
        Nav::Page(_) | Nav::BigPage(_) => Step::Out(nav),
    }
}

mod focus;
mod layout;

pub use super::cell_range::Cell;
pub use super::roving::{Arrow, Key, KeyEvent, Modifiers};
pub use focus::{GridFocus, Move, Reason, by_cell};
pub use layout::Grid;
