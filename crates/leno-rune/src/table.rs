//! Tables with sortable columns and a selection of rows or cells. The app
//! orders its rows, and only the rows in view are built.

mod picked;

use std::collections::HashSet;
use std::rc::Rc;

use leno::Side;
use leno::behavior::auto_scroll::{AutoScroll, Inset, Scroller};
pub use leno::behavior::cell_range::{Bounds as Range, Cell};
use leno::behavior::cell_range::{Effect, Input, Selection as Cells};
use leno::behavior::grid::{Arrow, Grid, Key as GridKey, KeyEvent as GridEvent, Modifiers, Nav};
pub use leno::pattern::table::{Order, Sort};
use picked::Picked;
use rune::{
    Direction, Drag, El, GrowthSpec, Key, KeyEvent, LiveRegion, Phase, Spring, Tx, a11y, col,
};

use crate::listbox::{modifiers, selected};
use crate::scroll_area::{self, Axis, ScrollArea};

/// What people can select.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    None,
    /// Whole rows. A press picks one, with Shift a range. Command or Control
    /// adds and removes one, as Space does.
    Row,
    /// A rectangle of cells, which copies as text.
    Cell,
}

/// What changed in the [`Model`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Order the rows by [`Model::sort`].
    Sort,
    Rows,
    Cells,
}

/// The order, the selection and the scroll position of one table.
#[derive(Clone, Debug, Default)]
pub struct Model {
    sort: Sort<String>,
    cells: Cells,
    picked: Picked,
    /// The cells from before a drag, for when it is cancelled.
    before: Option<Cells>,
    hovered: Option<usize>,
    area: ScrollArea,
    pull: AutoScroll<()>,
    pulled: f64,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start ordered by a column. Order the rows to match.
    #[must_use]
    pub fn sorted(mut self, column: impl Into<String>, order: Order) -> Self {
        self.sort = self.sort.by(column.into(), order);
        self
    }

    /// The order that the rows should have.
    pub fn sort(&self) -> &Sort<String> {
        &self.sort
    }

    /// The keys of the picked rows. A row that went away keeps its key here.
    pub fn picked(&self) -> &HashSet<String> {
        self.picked.keys()
    }

    pub fn is_picked(&self, key: &str) -> bool {
        self.picked.keys().contains(key)
    }

    /// Replace the picked rows.
    pub fn pick<K: Into<String>>(&mut self, keys: impl IntoIterator<Item = K>) {
        self.picked.set(keys.into_iter().map(Into::into).collect());
    }

    /// The cell that the next key acts on. A row is its first cell.
    pub fn active(&self) -> Option<Cell> {
        self.cells.active()
    }

    /// The selected cells, or the active one alone. After rows go away this can
    /// reach past the last one until the next key or press.
    pub fn range(&self) -> Option<Range> {
        self.cells.bounds()
    }

    /// Whether a drag is selecting cells.
    pub fn dragging(&self) -> bool {
        self.cells.dragging()
    }

    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    fn release(&mut self) {
        self.cells.on(Input::Release);
        self.before = None;
        self.pull.stop();
    }

    /// Scroll while a drag is held near an edge or past it. `y` is in the rows.
    fn follow(&mut self, id: &str, y: f32, tx: &mut Tx) {
        let [width, height] = self.area.view();
        let offset = self.area.offset()[1];
        let now = tx.clock();
        let passed = if tx.drag_repeat() {
            now - self.pulled
        } else {
            FRAME
        };
        self.pulled = now;
        #[expect(clippy::cast_possible_truncation, reason = "a few frames")]
        let frames = (passed / FRAME).clamp(0.0, 3.0) as f32;
        // A pointer beside the table still pulls it up and down.
        self.pull.update([width / 2.0, y - offset]);
        let steps = self.pull.tick(
            Some(&()),
            &[Scroller {
                key: (),
                parent: None,
                bounds: [0.0, 0.0, width, height],
                inset: Inset::default(),
                offset: [0.0, offset],
                limit: [0.0, self.area.reach(scroll_area::Side::Vertical)],
            }],
        );
        if let Some(step) = steps.first() {
            tx.scroll_to_y(view_key(id), offset + step.by[1] * frames);
            tx.drag_repeat_next_frame();
        }
    }
}

/// The length of the frame that [`AutoScroll`] steps by.
const FRAME: f64 = 1.0 / 60.0;

/// The key of a row, by its place in the order shown.
pub fn row_key(id: &str, row: usize) -> String {
    format!("{id}-row-{row}")
}

/// The key of a cell, by its place in the order shown.
pub fn cell_key(id: &str, cell: Cell) -> String {
    format!("{id}-cell-{}-{}", cell.row, cell.col)
}

/// The element key of the scrolling view.
pub fn view_key(id: &str) -> String {
    format!("{id}-rows")
}

/// Scroll a row into view in the table with this `id`.
pub fn reveal(id: &str, row: usize, tx: &mut Tx) {
    tx.scroll_into_view_in(view_key(id), row_key(id, row));
}

type Text<S, At> = Rc<dyn Fn(&S, At) -> String>;

/// A table as it is drawn, which its handlers read.
pub struct Table<S> {
    pub id: String,
    pub selection: Selection,
    /// How much of the width each column takes from the others.
    pub shares: Rc<[f32]>,
    pub rows: usize,
    /// The height of every row.
    pub height: f32,
    /// Identify a row wherever sorting moves it. Without this its number does,
    /// and a new order drops the picked rows.
    pub keys: Option<Text<S, usize>>,
    /// The text of a cell, which is also what gets copied.
    pub text: Text<S, Cell>,
}

impl<S> Clone for Table<S> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            selection: self.selection,
            shares: self.shares.clone(),
            rows: self.rows,
            height: self.height,
            keys: self.keys.clone(),
            text: self.text.clone(),
        }
    }
}

impl<S: 'static> Table<S> {
    /// Bind the element around the header and the rows.
    pub fn root(
        &self,
        element: El,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        changed: impl Fn(&mut S, Change, &mut Tx) + 'static,
    ) -> El {
        let element = model
            .area
            .area(element)
            .key(&self.id)
            .row_count(self.rows.saturating_add(1))
            .column_count(self.shares.len());
        if self.selection == Selection::None {
            return element.role("table");
        }
        let active = self.sized(&model.cells).active();
        let element = match active {
            Some(cell) if self.selection == Selection::Cell => {
                element.active_descendant(cell_key(&self.id, cell))
            }
            Some(cell) => element.active_descendant(row_key(&self.id, cell.row)),
            None => element,
        };
        let (keyed, entered, begin) = (self.clone(), self.clone(), get.clone());
        element
            .role("grid")
            .multiselectable(true)
            .focusable(true)
            .no_focus_ring()
            .on_focus_change(move |s: &mut S, inside, tx| {
                if inside && tx.focus_visible() {
                    entered.enter(s, &begin, tx);
                }
            })
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                tx.focused() == Some(&keyed.id) && keyed.key(s, event, &get, &changed, tx)
            })
    }

    /// One wide cell stands for the row unless cells are selected.
    fn columns(&self) -> usize {
        match self.selection {
            Selection::None => 0,
            Selection::Row => self.shares.len().min(1),
            Selection::Cell => self.shares.len(),
        }
    }

    fn sized(&self, cells: &Cells) -> Cells {
        let mut cells = cells.clone();
        cells.resize(self.rows, self.columns());
        cells
    }

    fn key_of(&self, s: &S, row: usize) -> String {
        match &self.keys {
            Some(keys) => keys(s, row),
            None => row.to_string(),
        }
    }

    fn listed(&self, s: &S) -> Vec<String> {
        (0..self.rows).map(|row| self.key_of(s, row)).collect()
    }

    /// Light a cell when the keyboard arrives.
    fn enter(&self, s: &mut S, get: &impl Fn(&mut S) -> &mut Model, tx: &mut Tx) {
        let mut cells = self.sized(&get(s).cells);
        if cells.active().is_none() {
            let picked = get(s).picked.clone();
            let some = self.selection == Selection::Row && !picked.keys().is_empty();
            let rows = if some { self.rows } else { 0 };
            let first = (0..rows).find(|row| picked.keys().contains(&self.key_of(s, *row)));
            cells.on(Input::Focus(Cell::new(first.unwrap_or_default(), 0)));
        }
        if let Some(cell) = cells.active() {
            reveal(&self.id, cell.row, tx);
        }
        get(s).cells = cells;
    }

    fn key(
        &self,
        s: &mut S,
        event: &KeyEvent,
        get: &impl Fn(&mut S) -> &mut Model,
        changed: &impl Fn(&mut S, Change, &mut Tx),
        tx: &mut Tx,
    ) -> bool {
        let mods = modifiers(event.mods);
        if mods.alt || self.rows == 0 {
            return false;
        }
        let was = get(s).cells.range();
        let model = get(s);
        model.cells = self.sized(&model.cells);
        let handled = match self.selection {
            Selection::None => false,
            Selection::Row => {
                let before = get(s).picked.clone();
                let handled = self.row_input(s, event, get, tx);
                if get(s).picked.keys() != before.keys() {
                    changed(s, Change::Rows, tx);
                }
                handled
            }
            Selection::Cell => {
                let handled = self.cell_input(s, event, get, tx);
                if get(s).cells.range() != was {
                    changed(s, Change::Cells, tx);
                }
                handled
            }
        };
        if handled {
            tx.instant();
        }
        handled
    }

    /// The row at one edge stays in view at the other.
    fn page(&self, model: &Model) -> usize {
        let [_, view] = model.area.view();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small count of whole rows"
        )]
        let rows = (view / self.height - 1.0).max(1.0) as usize;
        rows
    }

    fn cell_input(
        &self,
        s: &mut S,
        event: &KeyEvent,
        get: &impl Fn(&mut S) -> &mut Model,
        tx: &mut Tx,
    ) -> bool {
        let mods = modifiers(event.mods);
        if event.key == Key::Command('c') {
            let cells = get(s).cells.clone();
            if cells.active().is_some() {
                tx.copy(cells.text(|cell| (self.text)(s, cell)));
            }
            return cells.active().is_some();
        }
        if event.key == Key::Escape {
            let model = get(s);
            if let Some(before) = model.before.take().filter(|_| model.dragging()) {
                model.cells = before;
                model.cells.on(Input::Release);
                return true;
            }
            return !tx.key_repeat() && self.apply(s, Input::Escape, get, tx);
        }
        let input = if event.key == Key::Command('a') {
            Some(Input::All)
        } else if !is_space(&event.key) {
            None
        } else if mods.shift {
            Some(Input::Rows)
        } else if mods.command {
            Some(Input::Columns)
        } else {
            return false;
        };
        if let Some(input) = input {
            return self.apply(s, input, get, tx);
        }
        let Some(mut event) = grid_event(event, tx) else {
            return false;
        };
        get(s).hovered = None;
        let Some(from) = get(s).cells.active() else {
            self.enter(s, get, tx);
            return true;
        };
        if let GridKey::Arrow(arrow) = event.key
            && event.modifiers.command
            && !event.modifiers.shift
        {
            // With Command an arrow goes to the edge.
            let to = match arrow.inline(event.rtl) {
                Arrow::Up => Cell { row: 0, ..from },
                Arrow::Down => Cell {
                    row: self.rows.saturating_sub(1),
                    ..from
                },
                Arrow::Left => Cell { col: 0, ..from },
                Arrow::Right => Cell {
                    col: self.shares.len().saturating_sub(1),
                    ..from
                },
            };
            reveal(&self.id, to.row, tx);
            self.apply(s, Input::Focus(to), get, tx);
            return true;
        }
        if matches!(event.key, GridKey::PageUp | GridKey::PageDown) {
            event.modifiers = Modifiers::default();
        }
        let mut grid = Grid::new(self.rows, self.shares.len());
        grid.page_size = self.page(get(s));
        let effects = get(s).cells.keydown(&grid, event);
        self.show(&effects, tx);
        true
    }

    /// Whether the input did something.
    fn apply(
        &self,
        s: &mut S,
        input: Input,
        get: &impl Fn(&mut S) -> &mut Model,
        tx: &mut Tx,
    ) -> bool {
        let effects = get(s).cells.on(input);
        self.show(&effects, tx);
        !effects.is_empty()
    }

    fn show(&self, effects: &[Effect], tx: &mut Tx) {
        for effect in effects {
            match effect {
                Effect::Reveal(cell) => reveal(&self.id, cell.row, tx),
                Effect::Announce(range) => tx.announce(range.message(), LiveRegion::Polite),
                Effect::Focus(_) | Effect::Changed { .. } | Effect::Handled => {}
            }
        }
    }

    fn row_input(
        &self,
        s: &mut S,
        event: &KeyEvent,
        get: &impl Fn(&mut S) -> &mut Model,
        tx: &mut Tx,
    ) -> bool {
        let mods = modifiers(event.mods);
        if event.key == Key::Command('a') {
            let keys = self.listed(s);
            get(s).pick(keys);
            return true;
        }
        if event.key == Key::Escape {
            let some = !get(s).picked().is_empty() && !tx.key_repeat();
            if some {
                get(s).picked.set(HashSet::new());
            }
            return some;
        }
        let active = get(s).cells.active();
        if is_space(&event.key) {
            let Some(Cell { row, .. }) = active else {
                return false;
            };
            if !tx.key_repeat() {
                self.pick(s, (row, row), mods.shift, true, get);
            }
            return true;
        }
        let Some(event) = grid_event(event, tx) else {
            return false;
        };
        let nav = match event.key {
            GridKey::Home => Nav::First,
            GridKey::End => Nav::Last,
            GridKey::Arrow(Arrow::Up) if mods.command => Nav::First,
            GridKey::Arrow(Arrow::Down) if mods.command => Nav::Last,
            GridKey::Arrow(Arrow::Left | Arrow::Right) | GridKey::Other => return false,
            GridKey::Arrow(Arrow::Up | Arrow::Down) | GridKey::PageUp | GridKey::PageDown => {
                match Nav::from_event(GridEvent::new(event.key)) {
                    Some(nav) => nav,
                    None => return false,
                }
            }
        };
        get(s).hovered = None;
        let Some(from) = active else {
            self.enter(s, get, tx);
            return true;
        };
        let mut grid = Grid::new(self.rows, 1);
        grid.page_size = self.page(get(s));
        let to = grid.destination(from, nav).unwrap_or(from);
        get(s).cells.on(Input::Focus(to));
        reveal(&self.id, to.row, tx);
        if mods.shift {
            self.pick(s, (from.row, to.row), true, false, get);
        }
        true
    }

    /// Pick a row, with `range` everything from the last pick to it. `toggle`
    /// keeps the others.
    fn pick(
        &self,
        s: &mut S,
        (from, to): (usize, usize),
        range: bool,
        toggle: bool,
        get: &impl Fn(&mut S) -> &mut Model,
    ) {
        if range {
            let listed = self.listed(s);
            get(s).picked.extend(&listed, from, to);
        } else {
            let key = self.key_of(s, to);
            let picked = &mut get(s).picked;
            if toggle {
                picked.toggle(key);
            } else {
                picked.only(key);
            }
        }
    }

    /// The cell nearest to a point in the rows.
    fn at(&self, [x, y]: [f32; 2], width: f32, rtl: bool) -> Option<Cell> {
        let last = Cell::new(self.rows.checked_sub(1)?, self.shares.len().checked_sub(1)?);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the row is not negative, and is clamped to the last one"
        )]
        let row = (y / self.height).max(0.0) as usize;
        let total: f32 = self.shares.iter().sum();
        let x = if rtl { width - x } else { x };
        let mut end = 0.0;
        let col = self.shares.iter().position(|share| {
            end += share / total * width;
            x < end
        });
        Some(Cell::new(row.min(last.row), col.unwrap_or(last.col)))
    }

    /// The rows inside their scrolling `view`, with `marks` drawn over them.
    /// `row` draws one and binds it with [`Self::row`].
    pub fn body(
        &self,
        view: El,
        marks: impl IntoIterator<Item = El>,
        model: &Model,
        row: impl Fn(&S, usize) -> El + 'static,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        changed: impl Fn(&mut S, Change, &mut Tx) + Clone + 'static,
    ) -> El {
        let id = self.id.clone();
        let rows = col()
            .role("rowgroup")
            .w_full()
            .motion(Spring::NONE)
            .growth(GrowthSpec::default())
            .virtual_rows(
                self.rows,
                self.height,
                move |_: &S, at| row_key(&id, at).into(),
                row,
            );
        let content = col()
            .key(format!("{}-body", self.id))
            .w_full()
            .motion(Spring::NONE)
            .child(rows)
            .children(marks);
        let content = if self.selection == Selection::Cell {
            self.draggable(content, get.clone(), changed)
        } else {
            content
        };
        let leave = get.clone();
        let table = self.clone();
        let content = content
            .on_pointer_move_local(move |s: &mut S, p, tx| {
                let row = table.at([p.x, p.y], p.w, false).map(|cell| cell.row);
                let model = get(s);
                if p.touch() || model.dragging() || model.hovered == row {
                    tx.live_only();
                } else {
                    tx.instant();
                    model.hovered = row;
                }
            })
            .on_hover_change(move |s: &mut S, inside, tx| {
                if inside || leave(s).hovered.take().is_none() {
                    tx.live_only();
                } else {
                    tx.instant();
                }
            });
        let grid = self.selection != Selection::None;
        let view = model
            .area
            .viewport(view, &view_key(&self.id), Axis::Vertical, content)
            .motion(Spring::NONE);
        view.focusable(!grid && model.area.overflows(scroll_area::Side::Vertical))
    }

    fn draggable(
        &self,
        content: El,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        changed: impl Fn(&mut S, Change, &mut Tx) + Clone + 'static,
    ) -> El {
        let (acted, act) = (self.clone(), get.clone());
        let hear = changed.clone();
        let table = self.clone();
        content
            // A finger that moves up or down scrolls.
            .touch_drag_axis(true)
            .on_drag(move |s: &mut S, drag: &mut Drag, tx| {
                tx.instant();
                let was = get(s).cells.range();
                table.drag(s, drag, &get, tx);
                if get(s).cells.range() != was {
                    changed(s, Change::Cells, tx);
                }
            })
            .on_a11y_action(move |s: &mut S, key, action, tx| {
                let Some(cell) = (action == a11y::Action::Click)
                    .then(|| acted.cell_of(key))
                    .flatten()
                else {
                    return false;
                };
                let model = act(s);
                let was = model.cells.range();
                model.cells = acted.sized(&model.cells);
                model.cells.on(Input::Focus(cell));
                tx.focus(acted.id.clone(), false);
                if was.is_some() {
                    hear(s, Change::Cells, tx);
                }
                true
            })
    }

    fn cell_of(&self, key: &str) -> Option<Cell> {
        let place = key.strip_prefix(&format!("{}-cell-", self.id))?;
        let (row, col) = place.split_once('-')?;
        Some(Cell::new(row.parse().ok()?, col.parse().ok()?))
    }

    fn drag(&self, s: &mut S, drag: &Drag, get: &impl Fn(&mut S) -> &mut Model, tx: &mut Tx) {
        let rtl = drag.direction() == Direction::Rtl;
        let Some(cell) = self.at([drag.x, drag.y], drag.w, rtl) else {
            return;
        };
        let model = get(s);
        match drag.phase {
            Phase::Down => {
                tx.focus(self.id.clone(), false);
                model.before = Some(model.cells.clone());
                model.cells = self.sized(&model.cells);
                let shift = drag.press_mods().shift;
                model.cells.on(Input::Press { cell, shift });
            }
            Phase::Move => {
                model.cells.on(Input::Drag(cell));
                if model.dragging() && model.cells.range().is_some() {
                    model.follow(&self.id, drag.y, tx);
                }
            }
            Phase::Up => {
                if let Some(before) = model.before.take().filter(|_| drag.cancelled()) {
                    model.cells = before;
                }
                model.release();
            }
        }
    }

    /// Bind a row that [`Self::body`] draws.
    pub fn row(
        &self,
        element: El,
        s: &S,
        row: usize,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + 'static,
        changed: impl Fn(&mut S, Change, &mut Tx) + 'static,
    ) -> El {
        let element = element
            .role("row")
            .row_index(row.saturating_add(2))
            .h(self.height)
            .motion(Spring::NONE);
        if self.selection != Selection::Row {
            return element;
        }
        let table = self.clone();
        selected(element, self.is_picked(s, row, model))
            .focusable(false)
            .on_press(move |s: &mut S, tx: &mut Tx| {
                tx.instant();
                tx.focus(table.id.clone(), false);
                let mods = modifiers(tx.mods());
                let model = get(s);
                let before = model.picked.clone();
                model.cells = table.sized(&model.cells);
                let from = model.cells.active().map_or(row, |cell| cell.row);
                model.cells.on(Input::Focus(Cell::new(row, 0)));
                table.pick(s, (from, row), mods.shift, mods.command, &get);
                if get(s).picked.keys() != before.keys() {
                    changed(s, Change::Rows, tx);
                }
            })
    }

    /// Bind a cell of a row.
    pub fn cell(&self, element: El, s: &S, cell: Cell, model: &Model) -> El {
        let element = element
            .key(cell_key(&self.id, cell))
            .label((self.text)(s, cell))
            .column_index(cell.col.saturating_add(1));
        if self.selection != Selection::Cell {
            return element.role("cell");
        }
        selected(element.role("gridcell"), self.is_selected(cell, model))
            .a11y_actions(&[a11y::Action::Click])
    }

    /// Bind the title of a column. Give it a button from [`Self::sorter`] if it
    /// orders the rows.
    pub fn title(&self, element: El, column: usize, key: &str, model: &Model) -> El {
        element
            .role("columnheader")
            .column_index(column.saturating_add(1))
            .sorted(order(model, key).map(|order| order == Order::Ascending))
    }

    /// Bind the button in a title. It orders the rows by that column, then
    /// reverses them, then puts them back. `changed` hears of the order first and
    /// then of a selection that it cleared.
    pub fn sorter(
        &self,
        element: El,
        column: &str,
        get: impl Fn(&mut S) -> &mut Model + 'static,
        changed: impl Fn(&mut S, Change, &mut Tx) + 'static,
    ) -> El {
        let (column, keyed) = (column.to_owned(), self.keys.is_some());
        element
            .role("button")
            .focusable(true)
            .press_on_return()
            .on_press(move |s: &mut S, tx: &mut Tx| {
                tx.instant();
                let model = get(s);
                model.sort.press(column.clone());
                model.release();
                let cells = model.cells.range().is_some();
                model.cells.on(Input::Select(None));
                let rows = !keyed && !model.picked().is_empty();
                if rows {
                    model.picked = Picked::default();
                }
                changed(s, Change::Sort, tx);
                if rows {
                    changed(s, Change::Rows, tx);
                }
                if cells {
                    changed(s, Change::Cells, tx);
                }
            })
    }

    pub fn is_hovered(&self, row: usize, model: &Model) -> bool {
        model.hovered == Some(row)
    }

    pub fn is_picked(&self, s: &S, row: usize, model: &Model) -> bool {
        self.selection == Selection::Row && model.is_picked(&self.key_of(s, row))
    }

    /// Whether a cell is in a range of more than one.
    pub fn is_selected(&self, cell: Cell, model: &Model) -> bool {
        let cells = self.sized(&model.cells);
        cells.range().is_some() && cells.contains(cell)
    }

    /// The sides of a cell that lie on the edge of the range.
    pub fn edges(&self, cell: Cell, model: &Model) -> Vec<Side> {
        if self.selection != Selection::Cell {
            return Vec::new();
        }
        self.sized(&model.cells).edges(cell).unwrap_or_default()
    }

    /// Whether the next key acts on this cell. A row is its first cell.
    pub fn is_active(&self, cell: Cell, model: &Model) -> bool {
        self.sized(&model.cells).active() == Some(cell)
    }
}

/// How a column orders the rows now.
pub fn order(model: &Model, column: &str) -> Option<Order> {
    model.sort.order(&column.to_owned())
}

fn is_space(key: &Key) -> bool {
    matches!(key, Key::Text(text) if text == " ") || *key == Key::Command(' ')
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn grid_event(event: &KeyEvent, tx: &Tx) -> Option<GridEvent> {
    let key = match event.key {
        Key::Up => GridKey::Arrow(Arrow::Up),
        Key::Down => GridKey::Arrow(Arrow::Down),
        Key::Left => GridKey::Arrow(Arrow::Left),
        Key::Right => GridKey::Arrow(Arrow::Right),
        Key::Home => GridKey::Home,
        Key::End => GridKey::End,
        Key::PageUp => GridKey::PageUp,
        Key::PageDown => GridKey::PageDown,
        _ => return None,
    };
    Some(GridEvent {
        modifiers: modifiers(event.mods),
        rtl: tx.key_direction() == Direction::Rtl,
        ..GridEvent::new(key)
    })
}
