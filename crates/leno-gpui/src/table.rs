//! A table that builds only the rows in view. Keep a [`Table`] in the view. It
//! holds the order, the selection and the scrolling. The host keeps the rows
//! and sorts them. [`Table::layout`] gives the parts of one render.

mod picked;

use std::{
    cell::{Cell as Slot, RefCell},
    collections::HashSet,
    rc::Rc,
};

use gpui::{
    App, Bounds, ClickEvent, ClipboardItem, DispatchPhase, Div, EntityId, FocusHandle,
    KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollStrategy,
    SharedString, Stateful, UniformList, UniformListScrollHandle, Window, accesskit, canvas,
    prelude::*, uniform_list,
};
use leno::behavior::{
    auto_scroll::{AutoScroll, Inset, Scroller},
    cell_range::{Effect, Input, Selection as Cells},
    grid::{Grid, Nav},
    roving::{Arrow, Key, KeyEvent, Modifiers, Orientation},
};
pub use leno::{
    behavior::cell_range::{Bounds as Range, Cell},
    pattern::table::{Order, Sort},
};
use picked::Picked;

use crate::{
    held::{is_held, released},
    rows::{Motion, Pointer, Send},
    scroll_area::ScrollArea,
};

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

/// What changed in the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Sort,
    Rows,
    Cells,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub key: SharedString,
    pub title: SharedString,
    pub sortable: bool,
}

/// Hears about a change once the model has it.
pub type Handler = Rc<dyn Fn(Change, &mut Window, &mut App)>;

/// The table for one render.
pub struct Options {
    pub name: SharedString,
    pub columns: Vec<Column>,
    pub rows: usize,
    /// The height of every row.
    pub height: f32,
    pub selection: Selection,
    pub rtl: bool,
    pub disabled: bool,
    /// Identify a row wherever sorting moves it. Without this its number does,
    /// and a new order drops the picked rows.
    pub keys: Option<Rc<dyn Fn(usize) -> SharedString>>,
    /// The text of a cell, which is also what gets copied.
    pub text: Rc<dyn Fn(Cell) -> SharedString>,
    pub change: Handler,
}

struct State {
    focus: FocusHandle,
    focused: Slot<bool>,
    sort: RefCell<Sort<SharedString>>,
    cells: RefCell<Cells>,
    /// The cells from before a drag, for when Escape cancels it.
    before: RefCell<Option<Cells>>,
    picked: RefCell<Picked>,
    hovered: Slot<Option<usize>>,
    motion: Motion,
    area: ScrollArea,
    list: UniformListScrollHandle,
    /// Each header cell in the last frame.
    columns: RefCell<Vec<Bounds<Pixels>>>,
    pull: RefCell<AutoScroll<()>>,
    pointer: Slot<Option<Point<Pixels>>>,
}

/// A clonable handle to the order, the selection and the scrolling of a table.
#[derive(Clone)]
pub struct Table(Rc<State>);

impl Table {
    pub fn new(cx: &App) -> Self {
        let area = ScrollArea::new("rows", cx);
        let list = UniformListScrollHandle::new();
        list.0.borrow_mut().base_handle = area.handle().clone();
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            focused: Slot::default(),
            sort: RefCell::default(),
            cells: RefCell::default(),
            before: RefCell::default(),
            picked: RefCell::default(),
            hovered: Slot::default(),
            motion: Motion::default(),
            area,
            list,
            columns: RefCell::default(),
            pull: RefCell::default(),
            pointer: Slot::default(),
        }))
    }

    /// Start ordered by a column.
    #[must_use]
    pub fn sorted(self, column: impl Into<SharedString>, order: Order) -> Self {
        self.0.sort.replace(Sort::new().by(column.into(), order));
        self
    }

    /// The order that the rows should have.
    pub fn sort(&self) -> Sort<SharedString> {
        self.0.sort.borrow().clone()
    }

    /// The keys of the picked rows. A row that went away keeps its key here.
    pub fn picked(&self) -> HashSet<SharedString> {
        self.0.picked.borrow().keys().clone()
    }

    pub fn is_picked(&self, key: &str) -> bool {
        self.0.picked.borrow().keys().contains(key)
    }

    /// Replace the picked rows. Request a new frame after it.
    pub fn pick<K: Into<SharedString>>(&self, keys: impl IntoIterator<Item = K>) {
        let keys = keys.into_iter().map(Into::into).collect();
        self.0.picked.borrow_mut().set(keys);
    }

    /// The cell or row that the next key acts on.
    pub fn active(&self) -> Option<Cell> {
        self.0.cells.borrow().active()
    }

    /// The selected cells, or the active one alone.
    pub fn range(&self) -> Option<Range> {
        self.0.cells.borrow().bounds()
    }

    /// The row that a pointer moved over last, until it leaves or the rows move.
    pub fn hovered(&self) -> Option<usize> {
        self.0.hovered.get()
    }

    /// The scrolling of the rows, for drawing bars over them.
    pub fn area(&self) -> &ScrollArea {
        &self.0.area
    }

    /// Bring a row into view with the next frame.
    pub fn show(&self, row: usize) {
        self.0.list.scroll_to_item(row, ScrollStrategy::Nearest);
    }

    /// Whether the table has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Match the model to the rows of this render.
    pub fn layout(&self, options: Options, window: &mut Window, cx: &mut App) -> Parts {
        let state = &self.0;
        let columns = match options.selection {
            Selection::Cell => options.columns.len(),
            // One wide cell stands for the row.
            Selection::Row => options.columns.len().min(1),
            Selection::None => 0,
        };
        let mut cells = state.cells.borrow_mut();
        cells.resize(options.rows, columns);
        cells.rtl = options.rtl;
        if options.disabled {
            cells.on(Input::Release);
        }
        drop(cells);
        let gone = |row| options.disabled || row >= options.rows;
        if state.hovered.get().is_some_and(gone) {
            state.hovered.set(None);
            state.motion.still();
        }
        state
            .columns
            .borrow_mut()
            .resize(options.columns.len(), Bounds::default());
        if options.disabled && state.focus.is_focused(window) {
            window.blur(cx);
        }
        let parts = Parts(Rc::new(Bound {
            table: self.clone(),
            options,
            page: window.current_view(),
        }));
        let focused = self.is_focus_visible(window);
        if state.focused.replace(focused) != focused && focused {
            parts.0.enter();
        }
        parts.0.pull(window, cx);
        parts
    }
}

impl gpui::Focusable for Table {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}

struct Bound {
    table: Table,
    options: Options,
    page: EntityId,
}

/// The parts of one render, to bind to elements. A clone is cheap.
#[derive(Clone)]
pub struct Parts(Rc<Bound>);

impl Parts {
    /// Bind the element around the header and the rows. Give it an ID.
    pub fn root(&self, element: Stateful<Div>, window: &Window) -> Stateful<Div> {
        let bound = &self.0;
        let (state, options) = (&bound.table.0, &bound.options);
        let grid = options.selection != Selection::None;
        let element = if grid || options.disabled {
            element
        } else {
            state.area.control(element)
        };
        let element = element
            .role(if grid { Role::Grid } else { Role::Table })
            .aria_label(options.name.clone())
            .aria_row_count(options.rows + 1)
            .aria_column_count(options.columns.len())
            .when(grid, |el| {
                el.a11y_synthetic_children(|tree| tree.parent_node().set_multiselectable())
            });
        if options.disabled {
            return element.aria_description("Disabled");
        }
        let wheel = self.clone();
        let element = element
            .child(state.motion.follow(&state.area, self.pointer(), window))
            .on_scroll(move |_, _, cx| {
                // The rows move under a pointer that rests.
                let state = &wheel.0.table.0;
                state.motion.still();
                if state.hovered.take().is_some() {
                    cx.notify(wheel.0.page);
                }
            });
        if !grid {
            return element;
        }
        let (keys, drag) = (self.clone(), self.clone());
        released(element)
            .track_focus(&state.focus)
            .on_key_down(move |event, window, cx| {
                let bound = &keys.0;
                let own = bound.table.0.focus.is_focused(window);
                if own && !window.default_prevented() && bound.key(event, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify(bound.page);
                }
            })
            .child(
                canvas(|_, _, _| (), move |_, (), window, _| drag.follow(window))
                    .absolute()
                    .size_0(),
            )
    }

    fn pointer(&self) -> Send {
        let this = self.clone();
        Rc::new(move |pointer, _, cx| {
            let row = match pointer {
                Pointer::Point(row) => row.parse().ok(),
                Pointer::Leave | Pointer::Press(..) => None,
            };
            this.0.table.0.hovered.set(row);
            cx.notify(this.0.page);
        })
    }

    /// Bind the row of titles. Give it an ID.
    pub fn header(&self, element: Stateful<Div>) -> Stateful<Div> {
        element.role(Role::Row).aria_row_index(0)
    }

    /// Bind the title of a column. Give it an ID.
    pub fn title(&self, element: Stateful<Div>, column: usize) -> Stateful<Div> {
        let Some(line) = self.0.options.columns.get(column) else {
            return element;
        };
        let order = self.order(column);
        let this = self.clone();
        let place = move |bounds, _: &mut Window, _: &mut App| {
            let mut columns = this.0.table.0.columns.borrow_mut();
            if let Some(slot) = columns.get_mut(column) {
                *slot = bounds;
            }
        };
        element
            .role(Role::ColumnHeader)
            .aria_label(line.title.clone())
            .aria_column_index(column)
            .a11y_synthetic_children(move |tree| {
                if let Some(order) = order {
                    tree.parent_node().set_sort_direction(match order {
                        Order::Ascending => accesskit::SortDirection::Ascending,
                        Order::Descending => accesskit::SortDirection::Descending,
                    });
                }
            })
            .child(
                canvas(place, |_, (), _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
    }

    pub fn order(&self, column: usize) -> Option<Order> {
        let column = self.0.options.columns.get(column)?;
        self.0.table.0.sort.borrow().order(&column.key)
    }

    /// Bind the button in a title. It orders the rows by that column, then
    /// reverses them, then puts them back.
    pub fn sorter(&self, element: Stateful<Div>, column: usize) -> Stateful<Div> {
        let options = &self.0.options;
        let Some(line) = options.columns.get(column) else {
            return element;
        };
        let element = element.role(Role::Button).aria_label(line.title.clone());
        if options.disabled {
            return element.aria_description("Disabled");
        }
        let this = self.clone();
        let key = line.key.clone();
        element
            .tab_index(0)
            .on_click(move |_: &ClickEvent, window, cx| {
                let bound = &this.0;
                let state = &bound.table.0;
                state.sort.borrow_mut().press(key.clone());
                let dropped = {
                    let mut cells = state.cells.borrow_mut();
                    let some = cells.range().is_some();
                    cells.on(Input::Select(None));
                    some && bound.options.selection == Selection::Cell
                };
                let unpicked =
                    bound.options.keys.is_none() && !state.picked.take().keys().is_empty();
                cx.stop_propagation();
                cx.notify(bound.page);
                let change = &bound.options.change;
                change(Change::Sort, window, cx);
                if dropped {
                    change(Change::Cells, window, cx);
                }
                if unpicked {
                    change(Change::Rows, window, cx);
                }
            })
    }

    /// The scrolling list. `draw` builds one row in view. It must be as high
    /// as [`Options::height`].
    pub fn list(
        &self,
        draw: impl Fn(usize, &mut Window, &mut App) -> Stateful<Div> + 'static,
    ) -> UniformList {
        let rows = self.0.options.rows;
        uniform_list("rows", rows, move |range, window, cx| {
            range.map(|row| draw(row, window, cx)).collect()
        })
        .track_scroll(&self.0.table.0.list)
    }

    /// Bind a row. Give it an ID.
    pub fn row(&self, element: Stateful<Div>, row: usize) -> Stateful<Div> {
        let bound = &self.0;
        let options = &bound.options;
        let element = element.role(Role::Row).aria_row_index(row + 1);
        if options.disabled {
            return element;
        }
        let motion = &bound.table.0.motion;
        let element = motion.watch(element, row.to_string(), self.pointer());
        if options.selection != Selection::Row {
            return element;
        }
        let this = self.clone();
        element
            .aria_selected(self.is_picked(row))
            .when(self.is_active(Cell::new(row, 0)), |el| {
                el.aria_active_descendant()
            })
            .on_click(move |event, window, cx| {
                let mods = event.modifiers();
                this.0.press_row(row, mods, window, cx);
                cx.notify(this.0.page);
            })
    }

    /// Bind a cell. Give it an ID.
    pub fn cell(&self, element: Stateful<Div>, cell: Cell) -> Stateful<Div> {
        let options = &self.0.options;
        let element = element
            .aria_label((options.text)(cell))
            .aria_column_index(cell.col);
        if options.selection != Selection::Cell {
            return element.role(Role::Cell);
        }
        let element = element
            .role(Role::GridCell)
            .aria_selected(self.is_selected(cell));
        if options.disabled {
            return element;
        }
        let (press, act) = (self.clone(), self.clone());
        element
            .when(self.is_active(cell), Stateful::aria_active_descendant)
            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                act.0.press_cell(cell, false, window, cx);
                act.0.table.0.cells.borrow_mut().on(Input::Release);
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                press.0.table.0.pointer.set(None);
                press.0.press_cell(cell, event.modifiers.shift, window, cx);
            })
    }

    pub fn is_hovered(&self, row: usize) -> bool {
        self.0.table.hovered() == Some(row)
    }

    pub fn is_picked(&self, row: usize) -> bool {
        self.0.options.selection == Selection::Row && self.0.table.is_picked(&self.0.key_of(row))
    }

    /// Whether a cell is in a range of more than one.
    pub fn is_selected(&self, cell: Cell) -> bool {
        self.0.options.selection == Selection::Cell && {
            let cells = self.0.table.0.cells.borrow();
            cells.range().is_some() && cells.contains(cell)
        }
    }

    /// The sides of a cell that lie on the edge of the range.
    pub fn edges(&self, cell: Cell) -> Vec<leno::Side> {
        if self.0.options.selection != Selection::Cell {
            return Vec::new();
        }
        let cells = self.0.table.0.cells.borrow();
        cells.edges(cell).unwrap_or_default()
    }

    /// Whether the next key acts on this cell. A row is its first cell.
    pub fn is_active(&self, cell: Cell) -> bool {
        self.0.table.active() == Some(cell)
    }

    /// How much is selected, to announce it.
    pub fn status(&self) -> Option<String> {
        if self.0.options.selection != Selection::Cell {
            return None;
        }
        let cells = self.0.table.0.cells.borrow();
        cells.range().map(|range| range.bounds().message())
    }

    /// Follow a drag anywhere, including outside the window.
    fn follow(&self, window: &mut Window) {
        let this = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            let bound = &this.0;
            let state = &bound.table.0;
            if phase != DispatchPhase::Capture || !state.cells.borrow().dragging() {
                return;
            }
            if event.dragging() {
                state.pointer.set(Some(event.position));
                bound.drag(event.position, window, cx);
            } else {
                bound.release();
            }
            cx.notify(bound.page);
        });
        let this = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture
                && event.button == MouseButton::Left
                && this.0.table.0.cells.borrow().dragging()
            {
                this.0.release();
                cx.notify(this.0.page);
            }
        });
    }
}

impl Bound {
    fn key_of(&self, row: usize) -> SharedString {
        let named = self.options.keys.as_ref().map(|keys| keys(row));
        named.unwrap_or_else(|| row.to_string().into())
    }

    fn apply(&self, effects: Vec<Effect>, window: &mut Window, cx: &mut App) {
        for effect in effects {
            match effect {
                Effect::Reveal(cell) => self.table.show(cell.row),
                Effect::Changed { .. } => (self.options.change)(Change::Cells, window, cx),
                Effect::Focus(_) | Effect::Announce(_) | Effect::Handled => {}
            }
        }
    }

    fn on(&self, input: Input, window: &mut Window, cx: &mut App) {
        let effects = self.table.0.cells.borrow_mut().on(input);
        self.apply(effects, window, cx);
    }

    /// Light a cell when the keyboard arrives.
    fn enter(&self) {
        let mut cells = self.table.0.cells.borrow_mut();
        let at = cells.active().or_else(|| {
            let first = (0..self.options.rows).find(|&row| {
                self.options.selection == Selection::Row && self.table.is_picked(&self.key_of(row))
            });
            let cell = Cell::new(first.unwrap_or_default(), 0);
            cells.on(Input::Focus(cell));
            cells.active()
        });
        if let Some(cell) = at {
            self.table.show(cell.row);
        }
    }

    fn press_cell(&self, cell: Cell, shift: bool, window: &mut Window, cx: &mut App) {
        let state = &self.table.0;
        state.before.replace(Some(state.cells.borrow().clone()));
        self.on(Input::Press { cell, shift }, window, cx);
        cx.notify(self.page);
    }

    fn press_row(&self, row: usize, mods: gpui::Modifiers, window: &mut Window, cx: &mut App) {
        let from = self.table.active().map_or(row, |cell| cell.row);
        self.table
            .0
            .cells
            .borrow_mut()
            .on(Input::Focus(Cell::new(row, 0)));
        let key = self.key_of(row);
        self.pick(window, cx, |picked| {
            if mods.shift {
                picked.extend(self.options.rows, &|row| self.key_of(row), from, row);
            } else if mods.control || mods.platform {
                picked.toggle(key);
            } else {
                picked.only(key);
            }
        });
    }

    fn pick(&self, window: &mut Window, cx: &mut App, change: impl FnOnce(&mut Picked)) {
        let changed = {
            let mut picked = self.table.0.picked.borrow_mut();
            let before = picked.keys().clone();
            change(&mut picked);
            *picked.keys() != before
        };
        if changed {
            (self.options.change)(Change::Rows, window, cx);
        }
    }

    fn release(&self) {
        let state = &self.table.0;
        state.cells.borrow_mut().on(Input::Release);
        state.before.take();
        state.pointer.set(None);
        state.pull.borrow_mut().stop();
    }

    /// Return to the cells from before a drag.
    fn cancel(&self, window: &mut Window, cx: &mut App) {
        let state = &self.table.0;
        let before = state.before.take();
        self.release();
        let Some(mut before) = before else {
            return;
        };
        before.resize(self.options.rows, self.options.columns.len());
        before.on(Input::Release);
        let range = before.bounds();
        if state.cells.replace(before).bounds() != range {
            (self.options.change)(Change::Cells, window, cx);
        }
    }

    fn drag(&self, to: Point<Pixels>, window: &mut Window, cx: &mut App) {
        if let Some(cell) = self.under(to) {
            self.on(Input::Drag(cell), window, cx);
        }
    }

    /// The cell nearest to a point.
    fn under(&self, at: Point<Pixels>) -> Option<Cell> {
        let state = &self.table.0;
        let top = state.area.handle().bounds().top().as_f32();
        let top = top - state.area.offset(Orientation::Vertical);
        let row = ((at.y.as_f32() - top) / self.options.height).max(0.);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the row is not negative, and the selection clamps it"
        )]
        let row = row as usize;
        let columns = state.columns.borrow();
        let far = |bounds: &Bounds<Pixels>| {
            let (left, right) = (bounds.left() - at.x, at.x - bounds.right());
            left.max(right).max(Pixels::ZERO).as_f32()
        };
        let near = columns
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)));
        near.map(|(col, _)| Cell::new(row, col))
    }

    /// Scroll while a drag is held near an edge.
    fn pull(&self, window: &mut Window, cx: &mut App) {
        let state = &self.table.0;
        let Some(at) = state.pointer.get() else {
            return;
        };
        if !state.cells.borrow().dragging() {
            self.release();
            return;
        }
        let bounds = state.area.handle().bounds();
        let offset = state.area.offset(Orientation::Vertical);
        let reach = state.area.bar(Orientation::Vertical).reach();
        // A pointer beside the table still pulls it up and down.
        let x = at.x.clamp(bounds.left(), bounds.right().max(bounds.left()));
        let mut pull = state.pull.borrow_mut();
        pull.update([x.as_f32(), at.y.as_f32()]);
        let steps = pull.tick(
            Some(&()),
            &[Scroller {
                key: (),
                parent: None,
                bounds: [
                    bounds.left().as_f32(),
                    bounds.top().as_f32(),
                    bounds.size.width.as_f32(),
                    bounds.size.height.as_f32(),
                ],
                inset: Inset::default(),
                offset: [0., offset],
                limit: [0., reach],
            }],
        );
        let Some(step) = steps.first() else {
            return;
        };
        state
            .area
            .set_offset(Orientation::Vertical, offset + step.by[1]);
        if let Some(cell) = self.under(at) {
            let effects = state.cells.borrow_mut().on(Input::Drag(cell));
            if !effects.is_empty() {
                // The view that would hear this is being drawn.
                let change = self.options.change.clone();
                window.defer(cx, move |window, cx| change(Change::Cells, window, cx));
            }
        }
        window.request_animation_frame();
    }

    /// Returns whether the key did something here.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        if mods.alt || mods.function {
            return false;
        }
        let cells = self.options.selection == Selection::Cell;
        let state = &self.table.0;
        match stroke.key.as_str() {
            "a" if mods.secondary(cx) && !mods.shift => {
                if cells {
                    self.on(Input::All, window, cx);
                } else {
                    let keys = (0..self.options.rows).map(|row| self.key_of(row));
                    let keys = keys.collect();
                    self.pick(window, cx, |picked| picked.set(keys));
                }
                return true;
            }
            "c" if cells && mods.secondary(cx) && !mods.shift => {
                let selection = state.cells.borrow();
                if selection.active().is_none() {
                    return false;
                }
                let text = selection.text(|cell| (self.options.text)(cell).to_string());
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                return true;
            }
            "escape" if !mods.modified() => {
                if is_held(event, cx) {
                    return false;
                }
                if state.cells.borrow().dragging() {
                    self.cancel(window, cx);
                    return true;
                }
                let some = if cells {
                    state.cells.borrow().range().is_some()
                } else {
                    !state.picked.borrow().keys().is_empty()
                };
                if some && cells {
                    self.on(Input::Escape, window, cx);
                } else if some {
                    self.pick(window, cx, |picked| picked.set(HashSet::new()));
                }
                return some;
            }
            "space" => return event.is_held || self.space(mods, window, cx),
            _ => {}
        }
        let Some(event) = translate(stroke, self.options.rtl) else {
            return false;
        };
        state.motion.still();
        state.hovered.set(None);
        if self.table.active().is_none() {
            self.enter();
            return true;
        }
        if cells {
            self.cell_key(event, window, cx)
        } else {
            self.row_key(event, window, cx)
        }
    }

    fn space(&self, mods: gpui::Modifiers, window: &mut Window, cx: &mut App) -> bool {
        let Some(Cell { row, .. }) = self.table.active() else {
            return false;
        };
        if self.options.selection == Selection::Cell {
            let input = if mods.shift {
                Input::Rows
            } else if mods.control {
                Input::Columns
            } else {
                return false;
            };
            self.on(input, window, cx);
        } else {
            let key = self.key_of(row);
            self.pick(window, cx, |picked| {
                if mods.shift {
                    picked.extend(self.options.rows, &|row| self.key_of(row), row, row);
                } else {
                    picked.toggle(key);
                }
            });
        }
        true
    }

    fn grid(&self, columns: usize) -> Grid<'static> {
        let mut grid = Grid::new(self.options.rows, columns);
        let view = self.table.0.area.handle().bounds().size.height.as_f32();
        let mut page = 0;
        let mut left = view - self.options.height;
        // The row at one edge stays in view at the other.
        while left >= self.options.height {
            left -= self.options.height;
            page += 1;
        }
        grid.page_size = page.max(1);
        grid
    }

    fn cell_key(&self, mut event: KeyEvent, window: &mut Window, cx: &mut App) -> bool {
        let grid = self.grid(self.options.columns.len());
        if let Key::Arrow(arrow) = event.key
            && event.modifiers.command
            && !event.modifiers.shift
        {
            // With Command an arrow goes to the edge.
            let from = self.table.active().unwrap_or_default();
            let last = self.options.rows.saturating_sub(1);
            let to = match arrow.inline(event.rtl) {
                Arrow::Up => Cell { row: 0, ..from },
                Arrow::Down => Cell { row: last, ..from },
                Arrow::Left => Cell { col: 0, ..from },
                Arrow::Right => Cell {
                    col: self.options.columns.len().saturating_sub(1),
                    ..from
                },
            };
            self.on(Input::Focus(to), window, cx);
            self.table.show(to.row);
            return true;
        }
        if matches!(event.key, Key::PageUp | Key::PageDown) {
            event.modifiers = Modifiers::default();
        }
        let effects = self.table.0.cells.borrow_mut().keydown(&grid, event);
        self.apply(effects, window, cx);
        true
    }

    fn row_key(&self, event: KeyEvent, window: &mut Window, cx: &mut App) -> bool {
        let from = self.table.active().unwrap_or_default();
        let command = event.modifiers.command;
        let last = Nav::Last;
        let nav = match event.key {
            Key::Home => Nav::First,
            Key::End => last,
            Key::Arrow(Arrow::Up) if command => Nav::First,
            Key::Arrow(Arrow::Down) if command => last,
            Key::Arrow(Arrow::Left | Arrow::Right) | Key::Other => return false,
            Key::Arrow(Arrow::Up | Arrow::Down) | Key::PageUp | Key::PageDown => {
                match Nav::from_event(KeyEvent::new(event.key)) {
                    Some(nav) => nav,
                    None => return false,
                }
            }
        };
        let Some(to) = self.grid(1).destination(from, nav) else {
            return true;
        };
        self.table.0.cells.borrow_mut().on(Input::Focus(to));
        self.table.show(to.row);
        if event.modifiers.shift {
            self.pick(window, cx, |picked| {
                let keys = |row| self.key_of(row);
                picked.extend(self.options.rows, &keys, from.row, to.row);
            });
        }
        true
    }
}

fn translate(stroke: &gpui::Keystroke, rtl: bool) -> Option<KeyEvent> {
    let key = match stroke.key.as_str() {
        "up" => Key::Arrow(Arrow::Up),
        "down" => Key::Arrow(Arrow::Down),
        "left" => Key::Arrow(Arrow::Left),
        "right" => Key::Arrow(Arrow::Right),
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        _ => return None,
    };
    let mods = stroke.modifiers;
    Some(KeyEvent {
        modifiers: Modifiers {
            command: mods.control || mods.platform,
            shift: mods.shift,
            alt: false,
        },
        rtl,
        ..KeyEvent::new(key)
    })
}
