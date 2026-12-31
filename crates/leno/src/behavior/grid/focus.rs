// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Cell, Grid, KeyEvent, Nav};

pub fn by_cell(previous: Option<Cell>, next: Option<Cell>, mut notify: impl FnMut(Cell)) -> bool {
    let (Some(previous), Some(next)) = (previous, next) else {
        return true;
    };
    notify(previous);
    notify(next);
    false
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reason {
    ListNavigation,
    ItemPress,
    #[default]
    Imperative,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move<E = usize> {
    pub from: Option<Cell>,
    pub reveal: Cell,
    pub focus: Option<E>,
    pub reason: Reason,
    pub shift: bool,
}

impl<E> Move<E> {
    pub fn changed(&self) -> bool {
        self.from != Some(self.reveal)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Binding<E> {
    element: E,
    cell: Cell,
    connected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Pending<E> {
    target: Cell,
    before: Option<Cell>,
    from: Option<E>,
    rendered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridFocus<E = usize> {
    active: Option<Cell>,
    cells: Vec<Binding<E>>,
    pending: Option<Pending<E>>,
}

impl<E> Default for GridFocus<E> {
    fn default() -> Self {
        Self {
            active: None,
            cells: Vec::new(),
            pending: None,
        }
    }
}

impl<E: Clone + PartialEq> GridFocus<E> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active(&self) -> Option<Cell> {
        self.active
    }

    pub fn set_active(&mut self, cell: Option<Cell>) {
        if self.active != cell {
            self.pending = None;
            self.active = cell;
        }
    }

    pub fn is_active(&self, cell: Cell) -> bool {
        self.active == Some(cell)
    }

    fn entry(&self, grid: &Grid<'_>) -> Option<Cell> {
        self.active
            .filter(|cell| grid.allowed(*cell))
            .or_else(|| grid.first())
    }

    pub fn tab_index(&self, grid: &Grid<'_>, cell: Cell) -> i8 {
        if self.entry(grid) == Some(cell) {
            0
        } else {
            -1
        }
    }

    pub fn pending(&self) -> Option<Cell> {
        self.pending.as_ref().map(|wait| wait.target)
    }

    pub fn bind(&mut self, element: E, cell: Cell) {
        self.unbind(&element);
        self.cells.push(Binding {
            element,
            cell,
            connected: true,
        });
    }

    pub fn unbind(&mut self, element: &E) {
        self.cells.retain(|entry| entry.element != *element);
    }

    pub fn set_place(&mut self, element: &E, cell: Cell) {
        if let Some(entry) = self
            .cells
            .iter_mut()
            .find(|entry| entry.element == *element)
        {
            entry.cell = cell;
        }
    }

    pub fn set_connected(&mut self, element: &E, connected: bool) {
        if let Some(entry) = self
            .cells
            .iter_mut()
            .find(|entry| entry.element == *element)
        {
            entry.connected = connected;
        }
    }

    pub fn place_of(&self, element: &E) -> Option<Cell> {
        self.cells
            .iter()
            .find(|entry| entry.element == *element)
            .map(|entry| entry.cell)
    }

    pub fn element_at(&self, cell: Cell) -> Option<&E> {
        self.cells
            .iter()
            .rev()
            .find(|entry| entry.cell == cell && entry.connected)
            .map(|entry| &entry.element)
    }

    pub fn focus(&mut self, grid: &Grid<'_>, cell: Cell, active: Option<&E>) -> Option<Move<E>> {
        self.focus_with(grid, cell, active, Reason::Imperative, false)
    }

    pub fn focus_with(
        &mut self,
        grid: &Grid<'_>,
        cell: Cell,
        active: Option<&E>,
        reason: Reason,
        shift: bool,
    ) -> Option<Move<E>> {
        if !grid.allowed(cell) {
            return None;
        }
        let from = self.active.replace(cell);
        let target = self.element_at(cell).cloned();
        self.pending = target.is_none().then(|| Pending {
            target: cell,
            before: self.pending.as_ref().map_or(from, |wait| wait.before),
            from: active.cloned(),
            rendered: false,
        });
        Some(Move {
            from,
            reveal: cell,
            focus: target.filter(|element| Some(element) != active),
            reason,
            shift,
        })
    }

    pub fn keydown(
        &mut self,
        grid: &Grid<'_>,
        event: KeyEvent,
        active: Option<&E>,
    ) -> Option<Move<E>> {
        let Some(nav) = Nav::from_event(event) else {
            self.interrupt(active);
            return None;
        };
        let from = self.entry(grid)?;
        let to = grid.destination(from, nav)?;
        self.focus_with(
            grid,
            to,
            active,
            Reason::ListNavigation,
            event.modifiers.shift,
        )
    }

    pub fn after_bind(&mut self, active: Option<&E>) -> Option<E> {
        let wait = self.pending.as_ref()?;
        if active.is_some() && active != wait.from.as_ref() {
            self.interrupt(active);
            return None;
        }
        let target = self.element_at(wait.target)?.clone();
        self.pending = None;
        (active != Some(&target)).then_some(target)
    }

    pub fn next_task(&mut self) {
        if let Some(wait) = &mut self.pending {
            wait.rendered = true;
        }
    }

    pub fn blur_settled(&mut self, element: &E, connected: bool, active: Option<&E>) {
        if connected
            && active != Some(element)
            && self
                .pending
                .as_ref()
                .is_some_and(|wait| wait.rendered && wait.from.as_ref() == Some(element))
        {
            self.interrupt(active);
        }
    }

    pub fn interrupt(&mut self, focused_or_key_target: Option<&E>) {
        let Some(wait) = self.pending.take() else {
            return;
        };
        self.active = focused_or_key_target
            .and_then(|target| {
                self.cells
                    .iter()
                    .find(|entry| entry.connected && entry.element == *target)
            })
            .map(|entry| entry.cell)
            .or_else(|| wait.before.filter(|cell| self.element_at(*cell).is_some()));
    }

    pub fn destroy(&mut self) {
        *self = Self::default();
    }
}
