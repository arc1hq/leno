#![cfg(test)]

use std::{
    cell::{Cell as Slot, RefCell},
    rc::Rc,
};

use gpui::{
    Bounds, Context, Entity, Focusable, KeyDownEvent, Keystroke, Modifiers, MouseButton, Pixels,
    Point, Render, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use leno_gpui_ui::{
    Table,
    table::{Change, Model, Order, Selection},
    theme,
};

struct Bills {
    model: Model,
    rows: Vec<(String, u32)>,
    selection: Selection,
    keyed: bool,
    rtl: bool,
    disabled: bool,
    height: f32,
    width: f32,
    changes: Rc<RefCell<Vec<Change>>>,
    built: Rc<Slot<usize>>,
}

impl Render for Bills {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = self.rows.clone();
        let sort = self.model.sort();
        match sort.column().map(AsRef::as_ref) {
            Some("name") => rows.sort_by(|a, b| sort.apply(a.0.cmp(&b.0))),
            Some(_) => rows.sort_by(|a, b| sort.apply(a.1.cmp(&b.1))),
            None => {}
        }
        let rows = Rc::new(rows);
        let (keys, changes, built) = (rows.clone(), self.changes.clone(), self.built.clone());
        built.set(0);
        let view = cx.entity();
        let mut table = Table::new(theme(false), "bills", "Bills")
            .column("name", "Name")
            .column_end("amount", "Amount")
            .share("name", 2.)
            .sortable(&["name", "amount"])
            .selection(self.selection)
            .rtl(self.rtl)
            .disabled(self.disabled)
            .on_change(move |change, _, cx| {
                // A host may touch its view from here.
                view.update(cx, |_, cx| cx.notify());
                changes.borrow_mut().push(change);
            });
        if self.keyed {
            table = table.row_key(move |row| keys[row].0.clone().into());
        }
        let table = table.build(
            rows.len(),
            &self.model.clone(),
            move |cell| {
                built.set(built.get() + 1);
                let (name, amount) = &rows[cell.row];
                match cell.col {
                    0 => name.clone().into(),
                    _ => amount.to_string().into(),
                }
            },
            window,
            cx,
        );
        div()
            .size_full()
            .child(div().w(px(self.width)).h(px(self.height)).child(table))
    }
}

type View = Entity<Bills>;

fn open(
    cx: &mut TestAppContext,
    count: u32,
    selection: Selection,
) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Bills {
        model: Model::new(cx),
        rows: (0..count)
            .map(|n| (format!("Bill {n:05}"), n * 7 % 10))
            .collect(),
        selection,
        keyed: true,
        rtl: false,
        disabled: false,
        height: 240.,
        width: 308.,
        changes: Rc::default(),
        built: Rc::default(),
    });
    cx.simulate_resize(size(px(500.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Bills)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn model(view: &View, cx: &VisualTestContext) -> Model {
    view.read_with(cx, |v, _| v.model.clone())
}

fn bounds(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(String::leak(name.to_owned()))
}

fn cell(cx: &mut VisualTestContext, row: usize, col: usize) -> Point<Pixels> {
    bounds(cx, &format!("bills-cell-{row}-{col}"))
        .unwrap()
        .center()
}

fn down(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_move(at, None, modifiers);
    cx.simulate_mouse_down(at, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    down(cx, at, modifiers);
    cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("f13");
    let model = model(view, cx);
    cx.update(|window, cx| model.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

fn hold(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.run_until_parked();
}

/// The selected rectangle as top, left, bottom, right.
fn range(view: &View, cx: &VisualTestContext) -> Option<[usize; 4]> {
    let range = model(view, cx).range()?;
    Some([range.top, range.left, range.bottom, range.right])
}

fn picked(view: &View, cx: &VisualTestContext) -> Vec<u32> {
    let mut picked: Vec<u32> = model(view, cx)
        .picked()
        .iter()
        .map(|key| key.trim_start_matches("Bill ").parse().unwrap())
        .collect();
    picked.sort_unstable();
    picked
}

fn copied(cx: &mut VisualTestContext) -> Option<String> {
    cx.read_from_clipboard()?.text()
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    platform: false,
    function: false,
};

#[gpui::test]
fn only_the_rows_in_view_are_built_under_a_fixed_header(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10_000, Selection::Cell);
    assert_eq!(bounds(cx, "bills").unwrap().size.height, px(240.));
    let built = view.read_with(cx, |v, _| v.built.get());
    assert!(built < 60, "{built} cells");
    let title = bounds(cx, "bills-sort-name").unwrap();
    let position = cell(cx, 2, 0);
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-4000.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(bounds(cx, "bills-sort-name").unwrap(), title);
    assert!(bounds(cx, "bills-row-0").is_none());
    let row = bounds(cx, "bills-row-101").unwrap();
    assert_eq!(row.size.height, px(40.));
}

#[gpui::test]
fn a_short_table_is_as_high_as_its_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3, Selection::Cell);
    let table = bounds(cx, "bills").unwrap();
    assert_eq!(table.size.height, px(4. + 32. + 3. * 40. + 4.));
    let (name, amount) = (
        bounds(cx, "bills-cell-0-0").unwrap(),
        bounds(cx, "bills-cell-0-1").unwrap(),
    );
    assert_eq!((name.left(), name.size.width), (px(4.), px(192.)));
    assert_eq!((amount.right(), amount.size.width), (px(304.), px(108.)));
    let sort = bounds(cx, "bills-sort-amount").unwrap();
    assert_eq!(sort.right(), amount.right() - px(12.) + px(8.));
    set(&view, cx, |v| v.rtl = true);
    let name = bounds(cx, "bills-cell-0-0").unwrap();
    assert_eq!(name.right(), px(304.));
    set(&view, cx, |v| {
        v.rtl = false;
        v.width = 60.;
        v.rows.clear();
    });
    assert!(bounds(cx, "empty").unwrap().right() <= px(56.));
}

#[gpui::test]
fn a_title_sorts_up_then_down_then_not_at_all(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Cell);
    let sort = bounds(cx, "bills-sort-amount").unwrap().center();
    let table = model(&view, cx);
    let order = || table.sort().order(&"amount".into());
    let first = cell(cx, 0, 0);
    click(cx, first, Modifiers::default());
    cx.simulate_keystrokes("shift-down");
    click(cx, sort, Modifiers::default());
    assert_eq!(order(), Some(Order::Ascending));
    assert_eq!(range(&view, cx), Some([0, 0, 0, 0]), "the range is dropped");
    click(cx, sort, Modifiers::default());
    assert_eq!(order(), Some(Order::Descending));
    click(cx, sort, Modifiers::default());
    assert_eq!(order(), None);
    let changes = view.read_with(cx, |v, _| v.changes.borrow().clone());
    assert_eq!(changes.iter().filter(|c| **c == Change::Sort).count(), 3);
}

#[gpui::test]
fn sorting_keeps_the_scrolling_and_the_picked_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Row);
    let third = cell(cx, 3, 0);
    click(cx, third, Modifiers::default());
    assert_eq!(picked(&view, cx), [3]);
    focus(&view, cx);
    cx.simulate_keystrokes("end");
    let table = model(&view, cx);
    let offset = table.area().handle().offset();
    let sort = bounds(cx, "bills-sort-amount").unwrap().center();
    click(cx, sort, Modifiers::default());
    assert_eq!(table.area().handle().offset(), offset);
    assert_eq!(picked(&view, cx), [3]);
    // Numbers mean nothing once the rows moved.
    set(&view, cx, |v| v.keyed = false);
    table.pick(["3"]);
    click(cx, sort, Modifiers::default());
    assert!(table.picked().is_empty());
}

#[gpui::test]
fn the_keyboard_sorts_from_a_title(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3, Selection::Cell);
    focus(&view, cx);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let press = |cx: &mut VisualTestContext, key: &'static str| {
        cx.simulate_keystrokes(key);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
        cx.run_until_parked();
    };
    let table = model(&view, cx);
    press(cx, "enter");
    assert_eq!(table.sort().order(&"name".into()), Some(Order::Ascending));
    press(cx, "space");
    assert_eq!(table.sort().order(&"name".into()), Some(Order::Descending));
    let before = table.active();
    press(cx, "down");
    assert_eq!(table.active(), before, "arrows belong to the rows");
}

#[gpui::test]
fn a_drag_selects_cells_past_the_window_and_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4, Selection::Cell);
    let start = cell(cx, 1, 0);
    down(cx, start, Modifiers::default());
    assert_eq!(range(&view, cx), Some([1, 0, 1, 0]));
    drag(cx, point(px(900.), px(900.)));
    assert_eq!(range(&view, cx), Some([1, 0, 3, 1]));
    drag(cx, point(px(-50.), px(-50.)));
    assert_eq!(range(&view, cx), Some([0, 0, 1, 0]));
    let end = cell(cx, 2, 1);
    drag(cx, end);
    up(cx, end);
    drag(cx, start);
    assert_eq!(range(&view, cx), Some([1, 0, 2, 1]));
    let far = cell(cx, 3, 0);
    click(cx, far, SHIFT);
    assert_eq!(range(&view, cx), Some([1, 0, 3, 0]));
    click(cx, start, Modifiers::default());
    assert_eq!(range(&view, cx), Some([1, 0, 1, 0]));
}

#[gpui::test]
fn a_drag_held_at_the_edge_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 100, Selection::Cell);
    let start = cell(cx, 1, 0);
    down(cx, start, Modifiers::default());
    drag(cx, point(px(700.), px(400.)));
    for _ in 0..20 {
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    }
    let table = model(&view, cx);
    let offset = -table.area().handle().offset().y;
    assert!(offset > px(300.), "{offset}");
    let [top, _, bottom, right] = range(&view, cx).unwrap();
    assert_eq!((top, right), (1, 1));
    assert!(bottom > 10);
    up(cx, point(px(700.), px(400.)));
    cx.update(Window::simulate_next_frame);
    cx.run_until_parked();
    assert_eq!(-table.area().handle().offset().y, offset);
}

#[gpui::test]
fn arrows_move_shift_extends_and_the_range_copies(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Cell);
    focus(&view, cx);
    let at = |cx: &mut VisualTestContext, keys: &str| {
        cx.simulate_keystrokes(keys);
        range(&view, cx).unwrap()
    };
    assert_eq!(at(cx, "f13"), [0, 0, 0, 0]);
    assert_eq!(at(cx, "down right"), [1, 1, 1, 1]);
    assert_eq!(at(cx, "shift-down shift-left"), [1, 0, 2, 1]);
    cx.simulate_keystrokes("secondary-c");
    let text = copied(cx).unwrap();
    assert_eq!(text, "Bill 00001\t7\nBill 00002\t4");
    assert_eq!(at(cx, "escape"), [1, 1, 1, 1]);
    assert_eq!(at(cx, "secondary-a"), [0, 0, 29, 1]);
    assert_eq!(at(cx, "secondary-down"), [29, 1, 29, 1]);
    let row = bounds(cx, "bills-row-29").unwrap();
    assert_eq!(row.bottom(), px(236.));
    assert_eq!(at(cx, "secondary-up home"), [0, 0, 0, 0]);
    assert_eq!(bounds(cx, "bills-row-0").unwrap().top(), px(36.));
    assert_eq!(at(cx, "pagedown"), [4, 0, 4, 0]);
    assert_eq!(at(cx, "shift-space"), [4, 0, 4, 1]);
    assert_eq!(at(cx, "escape ctrl-space"), [0, 0, 29, 0]);
    set(&view, cx, |v| v.rtl = true);
    assert_eq!(at(cx, "left"), [4, 1, 4, 1]);
    assert_eq!(at(cx, "shift-right"), [4, 0, 4, 1]);
}

#[gpui::test]
fn rows_pick_one_many_and_a_range(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Row);
    let rows: Vec<_> = (0..4).map(|row| cell(cx, row, 1)).collect();
    let command = cx.update(|_, cx| Modifiers::secondary_key(cx));
    click(cx, rows[1], Modifiers::default());
    click(cx, rows[3], SHIFT);
    assert_eq!(picked(&view, cx), [1, 2, 3]);
    click(cx, rows[0], SHIFT);
    assert_eq!(picked(&view, cx), [0, 1], "the range turns about its start");
    click(cx, rows[3], command);
    assert_eq!(picked(&view, cx), [0, 1, 3]);
    click(cx, rows[0], command);
    assert_eq!(picked(&view, cx), [1, 3]);
    click(cx, rows[2], Modifiers::default());
    assert_eq!(picked(&view, cx), [2]);
    cx.simulate_keystrokes("down down");
    assert_eq!(picked(&view, cx), [2], "arrows only move");
    cx.simulate_keystrokes("space shift-down shift-down");
    assert_eq!(picked(&view, cx), [2, 4, 5, 6]);
    cx.simulate_keystrokes("shift-up");
    assert_eq!(picked(&view, cx), [2, 4, 5]);
    assert!(bounds(cx, "bills-row-5").unwrap().bottom() <= px(236.));
    cx.simulate_keystrokes("secondary-a");
    assert_eq!(picked(&view, cx).len(), 30);
    cx.simulate_keystrokes("escape");
    assert_eq!(picked(&view, cx), [] as [u32; 0]);
}

#[gpui::test]
fn a_held_space_toggles_once_and_held_arrows_repeat(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Row);
    focus(&view, cx);
    hold(cx, "down");
    hold(cx, "down");
    cx.simulate_keystrokes("space");
    hold(cx, "space");
    hold(cx, "escape");
    assert_eq!(picked(&view, cx), [2]);
}

#[gpui::test]
fn the_selection_fits_rows_that_go_away(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Cell);
    focus(&view, cx);
    cx.simulate_keystrokes("secondary-down shift-up");
    assert_eq!(range(&view, cx), Some([28, 0, 29, 0]));
    set(&view, cx, |v| v.rows.truncate(5));
    assert_eq!(range(&view, cx), Some([4, 0, 4, 0]));
    assert_eq!(bounds(cx, "bills-row-0").unwrap().top(), px(36.));
    set(&view, cx, |v| v.rows.clear());
    cx.simulate_keystrokes("down space secondary-a secondary-c escape");
    assert_eq!(range(&view, cx), None);
    set(&view, cx, |v| v.rows.push(("Bill 1".into(), 1)));
    cx.simulate_keystrokes("down");
    assert_eq!(range(&view, cx), Some([0, 0, 0, 0]));
}

#[gpui::test]
fn a_plain_table_scrolls_with_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::None);
    let table = model(&view, cx);
    let first = cell(cx, 0, 0);
    click(cx, first, Modifiers::default());
    assert_eq!(table.active(), None);
    cx.simulate_keystrokes("f13 end");
    assert_eq!(bounds(cx, "bills-row-29").unwrap().bottom(), px(236.));
}

#[gpui::test]
fn a_disabled_table_only_shows_its_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30, Selection::Cell);
    let start = cell(cx, 0, 0);
    down(cx, start, Modifiers::default());
    set(&view, cx, |v| v.disabled = true);
    let end = cell(cx, 2, 1);
    drag(cx, end);
    up(cx, end);
    assert_eq!(range(&view, cx), Some([0, 0, 0, 0]));
    let table = model(&view, cx);
    let sort = bounds(cx, "bills-sort-name").unwrap().center();
    click(cx, sort, Modifiers::default());
    assert_eq!(table.sort().column(), None);
    let focus = cx.update(|_, cx| table.focus_handle(cx));
    assert!(!cx.update(|window, _| focus.is_focused(window)));
}

#[gpui::test]
fn only_a_pointer_that_moves_lights_a_row(cx: &mut TestAppContext) {
    for selection in [Selection::None, Selection::Row, Selection::Cell] {
        let (view, cx) = open(cx, 100, selection);
        let lit = |cx: &VisualTestContext| model(&view, cx).hovered();
        let to = |cx: &mut VisualTestContext, at| {
            cx.simulate_mouse_move(at, None, Modifiers::default());
            cx.run_until_parked();
        };
        let position = cell(cx, 2, 0);
        to(cx, position);
        assert_eq!(lit(cx), Some(2));
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(-80.))),
            ..Default::default()
        });
        cx.run_until_parked();
        assert_eq!(lit(cx), None, "the rows moved, not the pointer");
        to(cx, position + point(px(1.), px(0.)));
        assert_eq!(lit(cx), Some(4));
        to(cx, point(px(450.), px(450.)));
        assert_eq!(lit(cx), None);
        to(cx, position);
        set(&view, cx, |v| v.disabled = true);
        assert_eq!(lit(cx), None);
        to(cx, position + point(px(2.), px(0.)));
        assert_eq!(lit(cx), None);
    }
}

#[gpui::test]
fn a_drag_that_ends_without_a_release_stops_the_scrolling(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 100, Selection::Cell);
    let start = cell(cx, 1, 0);
    down(cx, start, Modifiers::default());
    drag(cx, point(px(100.), px(400.)));
    set(&view, cx, |v| v.disabled = true);
    let table = model(&view, cx);
    let offset = table.area().handle().offset();
    set(&view, cx, |v| v.disabled = false);
    for _ in 0..5 {
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    }
    assert_eq!(table.area().handle().offset(), offset);
}

#[gpui::test]
fn escape_during_a_drag_brings_the_cells_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6, Selection::Cell);
    let first = cell(cx, 0, 0);
    click(cx, first, Modifiers::default());
    cx.simulate_keystrokes("shift-down");
    let (from, to) = (cell(cx, 2, 0), cell(cx, 3, 1));
    down(cx, from, Modifiers::default());
    drag(cx, to);
    assert_eq!(range(&view, cx), Some([2, 0, 3, 1]));
    view.read_with(cx, |v, _| v.changes.take());
    cx.simulate_keystrokes("escape");
    assert_eq!(range(&view, cx), Some([0, 0, 1, 0]));
    let changes = view.read_with(cx, |v, _| v.changes.take());
    assert_eq!(changes, [Change::Cells]);
    drag(cx, first);
    up(cx, first);
    assert_eq!(range(&view, cx), Some([0, 0, 1, 0]), "the drag is over");
}

#[gpui::test]
fn sorting_says_that_it_dropped_the_selection(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6, Selection::Cell);
    let sort = bounds(cx, "bills-sort-amount").unwrap().center();
    let first = cell(cx, 0, 0);
    click(cx, first, Modifiers::default());
    cx.simulate_keystrokes("shift-down");
    let taken = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.changes.take());
        click(cx, sort, Modifiers::default());
        view.read_with(cx, |v, _| v.changes.take())
    };
    assert_eq!(taken(cx), [Change::Sort, Change::Cells]);
    assert_eq!(taken(cx), [Change::Sort], "there was nothing to drop");
    set(&view, cx, |v| {
        v.selection = Selection::Row;
        v.keyed = false;
    });
    let row = cell(cx, 2, 0);
    click(cx, row, Modifiers::default());
    assert_eq!(taken(cx), [Change::Sort, Change::Rows]);
    assert_eq!(taken(cx), [Change::Sort]);
}

#[gpui::test]
fn the_table_hears_escape_go_up(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6, Selection::Cell);
    focus(&view, cx);
    cx.simulate_keystrokes("down");
    let step = std::time::Duration::from_millis(100);
    for _ in 0..3 {
        cx.simulate_keystrokes("shift-down");
        assert_eq!(range(&view, cx), Some([1, 0, 2, 0]));
        cx.simulate_keystrokes("escape");
        assert_eq!(range(&view, cx), Some([1, 0, 1, 0]));
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: Keystroke::parse("escape").unwrap(),
        });
        cx.executor().advance_clock(step);
    }
}
