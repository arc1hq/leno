// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/cell-range.md")]

mod clipboard;
#[cfg(test)]
mod tests;

pub use clipboard::{cells_to_text, text_to_cells};

use super::grid::{Grid, Key, KeyEvent, Nav};
use crate::Side;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
}

impl Cell {
    pub const fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }

    fn clamp(self, last: Self) -> Self {
        Self::new(self.row.min(last.row), self.col.min(last.col))
    }

    fn extend(self, nav: Nav, edge: bool, rtl: bool, last: Self) -> Option<Self> {
        let prev = |n: usize| if edge { 0 } else { n.saturating_sub(1) };
        let next = |n: usize, limit| if edge { limit } else { (n + 1).min(limit) };
        let Self { row, col } = self;
        Some(match nav {
            Nav::Up => Self::new(prev(row), col),
            Nav::Down => Self::new(next(row, last.row), col),
            Nav::Left | Nav::Right => {
                let forward = (nav == Nav::Right) != rtl;
                Self::new(
                    row,
                    if forward {
                        next(col, last.col)
                    } else {
                        prev(col)
                    },
                )
            }
            Nav::RowStart if !edge => Self::new(row, 0),
            Nav::RowEnd if !edge => Self::new(row, last.col),
            Nav::First | Nav::RowStart => Self::default(),
            Nav::Last | Nav::RowEnd => last,
            Nav::Page(_) | Nav::BigPage(_) => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellRange {
    pub anchor: Cell,
    pub end: Cell,
}

impl CellRange {
    pub fn bounds(self) -> Bounds {
        Bounds {
            top: self.anchor.row.min(self.end.row),
            left: self.anchor.col.min(self.end.col),
            bottom: self.anchor.row.max(self.end.row),
            right: self.anchor.col.max(self.end.col),
        }
    }

    fn clamp(self, last: Cell) -> Self {
        Self {
            anchor: self.anchor.clamp(last),
            end: self.end.clamp(last),
        }
    }

    fn rows(from: usize, to: usize, last: Cell) -> Self {
        Self {
            anchor: Cell::new(from, 0),
            end: Cell::new(to, last.col),
        }
    }

    fn columns(from: usize, to: usize, last: Cell) -> Self {
        Self {
            anchor: Cell::new(0, from),
            end: Cell::new(last.row, to),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub top: usize,
    pub left: usize,
    pub bottom: usize,
    pub right: usize,
}

impl Bounds {
    pub fn contains(self, cell: Cell) -> bool {
        (self.top..=self.bottom).contains(&cell.row) && (self.left..=self.right).contains(&cell.col)
    }

    pub fn message(self) -> String {
        let rows = self.bottom.saturating_sub(self.top).saturating_add(1);
        let cols = self.right.saturating_sub(self.left).saturating_add(1);
        if rows == 1 && cols == 1 {
            return "1 cell selected".into();
        }
        let row = if rows == 1 { "row" } else { "rows" };
        let col = if cols == 1 { "column" } else { "columns" };
        format!("{rows} {row} by {cols} {col} selected")
    }

    pub fn edges(self, cell: Cell) -> Option<Vec<Side>> {
        self.contains(cell).then(|| {
            [
                (cell.row == self.top, Side::Top),
                (cell.col == self.right, Side::Right),
                (cell.row == self.bottom, Side::Bottom),
                (cell.col == self.left, Side::Left),
            ]
            .into_iter()
            .filter_map(|(at, side)| at.then_some(side))
            .collect()
        })
    }

    fn outside(self, other: Option<Self>, mut notify: impl FnMut(Cell)) {
        let mut visit = |row, left, right| {
            for col in left..=right {
                notify(Cell::new(row, col));
            }
        };
        for row in self.top..=self.bottom {
            if let Some(b) = other.filter(|b| (b.top..=b.bottom).contains(&row)) {
                if self.left < b.left {
                    visit(row, self.left, self.right.min(b.left - 1));
                }
                if self.right > b.right {
                    visit(row, self.left.max(b.right + 1), self.right);
                }
            } else {
                visit(row, self.left, self.right);
            }
        }
    }
}

pub fn by_cell_range(
    before: Option<CellRange>,
    after: Option<CellRange>,
    mut notify: impl FnMut(Cell),
) {
    let old = before.map(CellRange::bounds);
    let new = after.map(CellRange::bounds);
    if old == new {
        return;
    }
    if let Some(b) = old {
        b.outside(new, &mut notify);
    }
    if let Some(b) = new {
        b.outside(old, &mut notify);
    }
    if let (Some(a), Some(b)) = (old, new) {
        let left = a.left.max(b.left);
        let right = a.right.min(b.right);
        let top = a.top.max(b.top);
        let bottom = a.bottom.min(b.bottom);
        if left > right {
            return;
        }
        for row in top..=bottom {
            if (row == top && a.top != b.top) || (row == bottom && a.bottom != b.bottom) {
                for col in left..=right {
                    notify(Cell::new(row, col));
                }
            } else {
                if a.left != b.left {
                    notify(Cell::new(row, left));
                }
                if a.right != b.right && (left != right || a.left == b.left) {
                    notify(Cell::new(row, right));
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Navigation,
    Press,
    Drag,
    Imperative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Select(Option<CellRange>),
    Focus(Cell),
    Extend { nav: Nav, edge: bool },
    Rows,
    Columns,
    All,
    Escape,
    Press { cell: Cell, shift: bool },
    Drag(Cell),
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Focus(Cell),
    Reveal(Cell),
    Changed {
        range: Option<CellRange>,
        reason: Reason,
    },
    Announce(Bounds),
    Handled,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    last: Option<Cell>,
    active: Option<Cell>,
    range: Option<CellRange>,
    dragging: Option<Cell>,
    pub rtl: bool,
}

impl Selection {
    pub fn new(rows: usize, cols: usize) -> Self {
        let mut selection = Self::default();
        selection.resize(rows, cols);
        selection
    }

    pub fn resize(&mut self, rows: usize, cols: usize) {
        self.last = rows
            .checked_sub(1)
            .zip(cols.checked_sub(1))
            .map(|(r, c)| Cell::new(r, c));
        self.active = self.active.zip(self.last).map(|(c, last)| c.clamp(last));
        self.range = self.range.zip(self.last).map(|(r, last)| r.clamp(last));
        self.dragging = self
            .dragging
            .filter(|c| self.last.is_some_and(|last| c.clamp(last) == *c));
    }

    pub fn active(&self) -> Option<Cell> {
        self.active
    }
    pub fn range(&self) -> Option<CellRange> {
        self.range
    }
    pub fn dragging(&self) -> bool {
        self.dragging.is_some()
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.range.map(CellRange::bounds).or_else(|| {
            self.active.map(|cell| {
                CellRange {
                    anchor: cell,
                    end: cell,
                }
                .bounds()
            })
        })
    }

    pub fn contains(&self, cell: Cell) -> bool {
        self.bounds().is_some_and(|b| b.contains(cell))
    }

    pub fn edges(&self, cell: Cell) -> Option<Vec<Side>> {
        self.range?.bounds().edges(cell)
    }

    pub fn text(&self, mut read: impl FnMut(Cell) -> String) -> String {
        let mut result = String::new();
        if let Some(b) = self.bounds() {
            for row in b.top..=b.bottom {
                if row > b.top {
                    result.push('\n');
                }
                for col in b.left..=b.right {
                    if col > b.left {
                        result.push('\t');
                    }
                    clipboard::append(&mut result, &read(Cell::new(row, col)));
                }
            }
        }
        result
    }

    pub fn select_rows(&mut self, from: usize, to: usize) -> Vec<Effect> {
        self.on(Input::Select(
            self.last.map(|last| CellRange::rows(from, to, last)),
        ))
    }

    pub fn select_columns(&mut self, from: usize, to: usize) -> Vec<Effect> {
        self.on(Input::Select(
            self.last.map(|last| CellRange::columns(from, to, last)),
        ))
    }

    pub fn select_all(&mut self) -> Vec<Effect> {
        self.select_rows(0, self.last.map_or(0, |last| last.row))
    }

    pub fn keydown(&mut self, grid: &Grid<'_>, mut event: KeyEvent) -> Vec<Effect> {
        if self.last.is_none() || event.ignored() {
            return vec![];
        }
        if event.modifiers.shift && matches!(event.key, Key::Arrow(_) | Key::Home | Key::End) {
            let edge = event.modifiers.command;
            self.rtl = event.rtl;
            event.rtl = false;
            event.modifiers.command = false;
            if let Some(nav) = Nav::from_event(event) {
                return self.on(Input::Extend { nav, edge });
            }
        }
        let Some(nav) = Nav::from_event(event) else {
            return vec![];
        };
        let Some(target) = self
            .active
            .or_else(|| grid.first())
            .and_then(|from| grid.destination(from, nav))
        else {
            return vec![];
        };
        let mut effects = self.on(Input::Focus(target));
        effects.push(Effect::Reveal(target));
        effects.push(Effect::Focus(target));
        effects
    }

    pub fn on(&mut self, input: Input) -> Vec<Effect> {
        self.on_with(input, |_, _| true)
    }

    pub fn on_with(
        &mut self,
        input: Input,
        accept: impl FnOnce(Option<CellRange>, Reason) -> bool,
    ) -> Vec<Effect> {
        let Some(last) = self.last else { return vec![] };
        let mut effects = Vec::new();
        let active = self.active.unwrap_or_default();
        let range = self.range.unwrap_or(CellRange {
            anchor: active,
            end: active,
        });
        let bounds = range.bounds();
        let (next, reason) = match input {
            Input::Select(next) => (next, Reason::Imperative),
            Input::Focus(cell) => {
                self.active = Some(cell.clamp(last));
                self.dragging = None;
                (None, Reason::Navigation)
            }
            Input::Extend { nav, edge } => {
                let Some(end) = range.end.extend(nav, edge, self.rtl, last) else {
                    return effects;
                };
                effects.push(Effect::Reveal(end));
                (
                    (end != range.anchor).then_some(CellRange { end, ..range }),
                    Reason::Navigation,
                )
            }
            Input::All => (Some(CellRange::rows(0, last.row, last)), Reason::Navigation),
            Input::Rows => (
                Some(CellRange::rows(bounds.top, bounds.bottom, last)),
                Reason::Navigation,
            ),
            Input::Columns => (
                Some(CellRange::columns(bounds.left, bounds.right, last)),
                Reason::Navigation,
            ),
            Input::Escape if self.range.is_some() => (None, Reason::Navigation),
            Input::Escape => return effects,
            Input::Press { cell, shift } => {
                let cell = cell.clamp(last);
                if shift && self.active.is_some() {
                    self.dragging = None;
                    (Some(CellRange { end: cell, ..range }), Reason::Press)
                } else {
                    self.active = Some(cell);
                    self.dragging = Some(cell);
                    effects.push(Effect::Focus(cell));
                    (None, Reason::Press)
                }
            }
            Input::Drag(cell) => {
                let Some(anchor) = self.dragging else {
                    return effects;
                };
                let end = cell.clamp(last);
                (
                    (end != anchor).then_some(CellRange { anchor, end }),
                    Reason::Drag,
                )
            }
            Input::Release => {
                self.dragging = None;
                return effects;
            }
        };
        let next = next.map(|r| r.clamp(last));
        if self.range != next && accept(next, reason) {
            self.range = next;
            effects.push(Effect::Changed {
                range: next,
                reason,
            });
            if reason == Reason::Navigation
                && !matches!(input, Input::Focus(_))
                && let Some(selected) = self.bounds()
            {
                effects.push(Effect::Announce(selected));
            }
        }
        if effects.is_empty()
            && matches!(
                input,
                Input::All | Input::Rows | Input::Columns | Input::Escape
            )
        {
            effects.push(Effect::Handled);
        }
        effects
    }
}
