// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Arrow, Cell, Key, KeyEvent, Nav, Way};
use std::cell::OnceCell;

pub struct Grid<'a> {
    rows: usize,
    cols: usize,
    pub page_size: usize,
    disabled: &'a dyn Fn(Cell) -> bool,
    first: OnceCell<Option<Cell>>,
}

impl<'a> Grid<'a> {
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            page_size: 10,
            disabled: &|_| false,
            first: OnceCell::new(),
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: &'a dyn Fn(Cell) -> bool) -> Self {
        self.disabled = disabled;
        self.invalidate();
        self
    }

    pub fn invalidate(&mut self) {
        self.first.take();
    }

    pub fn allowed(&self, cell: Cell) -> bool {
        cell.row < self.rows && cell.col < self.cols && !(self.disabled)(cell)
    }

    fn row(&self, row: usize, way: Way) -> Option<Cell> {
        if row >= self.rows {
            return None;
        }
        let mut cells = (0..self.cols).map(|col| Cell::new(row, col));
        match way {
            Way::Ahead => cells.find(|cell| self.allowed(*cell)),
            Way::Back => cells.rev().find(|cell| self.allowed(*cell)),
        }
    }

    pub fn first(&self) -> Option<Cell> {
        *self.first.get_or_init(|| {
            if self.cols == 0 {
                return None;
            }
            (0..self.rows).find_map(|row| self.row(row, Way::Ahead))
        })
    }

    pub fn last(&self) -> Option<Cell> {
        if self.cols == 0 {
            return None;
        }
        (0..self.rows)
            .rev()
            .find_map(|row| self.row(row, Way::Back))
    }

    fn page(&self, from: Cell, way: Way) -> Option<Cell> {
        let last = self.rows.checked_sub(1)?;
        let cell = |row| Cell::new(row, from.col);
        match way {
            Way::Ahead => {
                let start = from.row.saturating_add(self.page_size).min(last);
                (start..=last)
                    .chain((from.row..start).rev())
                    .map(cell)
                    .find(|next| self.allowed(*next))
            }
            Way::Back => {
                let start = from.row.saturating_sub(self.page_size);
                (0..=start)
                    .rev()
                    .chain(start + 1..=from.row)
                    .map(cell)
                    .find(|next| self.allowed(*next))
            }
        }
    }

    pub fn destination(&self, from: Cell, nav: Nav) -> Option<Cell> {
        let Cell { row, col } = from;
        if row >= self.rows || col >= self.cols {
            return None;
        }
        let in_row = |col| Cell::new(row, col);
        let in_col = |row| Cell::new(row, col);
        let can = |next: &Cell| self.allowed(*next);
        let target = match nav {
            Nav::Left => (0..col).rev().map(in_row).find(can),
            Nav::Right => (col + 1..self.cols).map(in_row).find(can),
            Nav::Up => (0..row).rev().map(in_col).find(can),
            Nav::Down => (row + 1..self.rows).map(in_col).find(can),
            Nav::RowStart => self.row(row, Way::Ahead),
            Nav::RowEnd => self.row(row, Way::Back),
            Nav::First => self.first(),
            Nav::Last => self.last(),
            Nav::Page(way) => self.page(from, way),
            Nav::BigPage(_) => return None,
        };
        target.or_else(|| self.allowed(from).then_some(from))
    }
}

impl Nav {
    pub fn from_event(event: KeyEvent) -> Option<Self> {
        if event.ignored() {
            return None;
        }
        let command = event.modifiers.command;
        match event.key {
            Key::Arrow(arrow) if !command => Some(match arrow.inline(event.rtl) {
                Arrow::Left => Self::Left,
                Arrow::Right => Self::Right,
                Arrow::Up => Self::Up,
                Arrow::Down => Self::Down,
            }),
            Key::Home => Some(if command { Self::First } else { Self::RowStart }),
            Key::End => Some(if command { Self::Last } else { Self::RowEnd }),
            Key::PageUp => Some(Self::Page(Way::Back)),
            Key::PageDown => Some(Self::Page(Way::Ahead)),
            Key::Arrow(_) | Key::Other => None,
        }
    }
}
