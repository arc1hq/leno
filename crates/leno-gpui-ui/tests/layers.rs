#![cfg(test)]
//! Menus and lists that lose their focus, their room or their place.

use gpui::{
    Bounds, Context, Entity, FocusHandle, Focusable, LongPressEvent, Modifiers, MouseButton,
    Pixels, Point, Render, TestAppContext, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use leno_gpui_ui::{
    ContextMenu, Menu, Panel, Popup, Select, Table,
    dropdown::{Dropdown, Row},
    select,
    table::{self, Selection},
    theme,
};

struct Page {
    menu: Dropdown,
    select: select::Model,
    outer: Dropdown,
    inner: Dropdown,
    field: FocusHandle,
    dialog: Popup,
    table: table::Model,
    shown: bool,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let items = ["a", "b", "c"].map(|key| select::Item::new(key, key));
        let menu = Menu::new(t, "Tools").build(&self.menu, |_, _, _| {}, window, cx);
        let select =
            Select::new(t, "Format").build(&self.select, &items, None, |_, _, _| {}, window, cx);
        let inner = ContextMenu::new(t, "File").build(
            div().id("file").size(px(60.)),
            &self.inner,
            |_, _, _| {},
            window,
            cx,
        );
        let outer = ContextMenu::new(t, "Folder").build(
            div().id("folder").w(px(300.)).h(px(80.)).child(inner),
            &self.outer,
            |_, _, _| {},
            window,
            cx,
        );
        let table = Table::new(t, "rows", "Rows")
            .column("name", "Name")
            .selection(Selection::Cell)
            .build(
                4,
                &self.table.clone(),
                |cell| cell.row.to_string().into(),
                window,
                cx,
            );
        let dialog = Panel::new(t, "Open", "Rows", "Pick some.", "Done")
            .content(div().h(px(180.)).child(table))
            .build(&self.dialog.clone(), window, cx);
        let field = div().id("field").size(px(20.)).track_focus(&self.field);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(field)
            .child(outer)
            .child(dialog)
            .when(self.shown, |el| el.child(menu).child(select))
    }
}

type View = Entity<Page>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Page {
        menu: Dropdown::new("tools", vec![Row::item("Cut"), Row::item("Copy")], cx),
        select: select::Model::new("format", cx),
        outer: Dropdown::new("outer", vec![Row::item("New"), Row::item("Sort")], cx),
        inner: Dropdown::new("inner", vec![Row::item("Open"), Row::item("Move")], cx),
        field: cx.focus_handle(),
        dialog: Popup::dialog("dialog", cx),
        table: table::Model::new(cx),
        shown: true,
    });
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name).unwrap_or_default()
}

fn focus(cx: &mut VisualTestContext, handle: &FocusHandle) {
    cx.update(|window, cx| handle.focus(window, cx));
    cx.run_until_parked();
}

fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn a_menu_and_a_list_close_when_focus_leaves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (menu, select, outer, field) = view.read_with(cx, |v, _| {
        (
            v.menu.clone(),
            v.select.clone(),
            v.outer.clone(),
            v.field.clone(),
        )
    });
    let handle = cx.update(|_, cx| menu.focus_handle(cx));
    focus(cx, &handle);
    cx.simulate_keystrokes("down down");
    assert!(menu.is_open());
    focus(cx, &field);
    assert!(!menu.is_open());
    assert!(cx.debug_bounds("tools:menu:0").is_none(), "it is gone too");
    let handle = cx.update(|_, cx| select.focus_handle(cx));
    focus(cx, &handle);
    cx.simulate_keystrokes("down down");
    assert!(select.is_open());
    focus(cx, &field);
    assert!(!select.is_open());
    let at = bounds(cx, "outer").center();
    right_click(cx, at);
    assert!(outer.is_open());
    focus(cx, &field);
    assert!(!outer.is_open());
}

#[gpui::test]
fn a_menu_that_leaves_the_page_comes_back_closed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (menu, select) = view.read_with(cx, |v, _| (v.menu.clone(), v.select.clone()));
    for at in ["tools", "format"] {
        let spot = bounds(cx, at).center();
        cx.simulate_click(spot, Modifiers::default());
        cx.run_until_parked();
        assert!(menu.is_open() || select.is_open());
        for shown in [false, true] {
            view.update(cx, |v, cx| {
                v.shown = shown;
                cx.notify();
            });
            cx.run_until_parked();
            assert!(!menu.is_open() && !select.is_open(), "{at}");
        }
    }
}

#[gpui::test]
fn one_context_menu_is_open_where_areas_nest(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (outer, inner) = view.read_with(cx, |v, _| (v.outer.clone(), v.inner.clone()));
    let area = bounds(cx, "outer");
    // The menu opens beside the area inside this one.
    let beside = point(area.right() - px(10.), area.top() + px(4.));
    let file = bounds(cx, "inner").center();
    let press = |at| LongPressEvent {
        phase: TouchPhase::Started,
        start_position: at,
        position: at,
    };
    for touch in [false, true] {
        let ask = |cx: &mut VisualTestContext, at| {
            if touch {
                cx.simulate_event(press(at));
                cx.run_until_parked();
            } else {
                right_click(cx, at);
            }
        };
        ask(cx, beside);
        assert!(outer.is_open() && !inner.is_open());
        ask(cx, file);
        assert!(!outer.is_open() && inner.is_open());
        ask(cx, beside);
        assert!(outer.is_open() && !inner.is_open());
        ask(cx, beside - point(px(20.), px(0.)));
        assert!(outer.is_open(), "it moves within its own area");
        cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn a_tall_menu_leaves_its_trigger_in_view(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    menu.replace_rows((0..40).map(|_| Row::item("Row")).collect());
    let trigger = bounds(cx, "tools");
    cx.simulate_click(trigger.center(), Modifiers::default());
    cx.run_until_parked();
    let list = bounds(cx, "tools:menu:0");
    assert_eq!(list.top(), trigger.bottom() + px(4.));
    assert_eq!(list.bottom(), px(492.));
    cx.simulate_resize(size(px(600.), px(320.)));
    cx.run_until_parked();
    let list = bounds(cx, "tools:menu:0");
    assert_eq!(list.size.height, px(240.), "it still shows enough rows");
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    let step = std::time::Duration::from_millis(ms);
    cx.executor().advance_clock(step);
    cx.run_until_parked();
}

#[gpui::test]
fn a_key_up_that_nothing_heard_does_not_cost_the_next_press(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (outer, dialog) = view.read_with(cx, |v, _| (v.outer.clone(), v.dialog.clone()));
    let at = bounds(cx, "outer").bottom_right() - point(px(10.), px(10.));
    for _ in 0..3 {
        right_click(cx, at);
        assert!(outer.is_open());
        wait(cx, 200);
        cx.simulate_keystrokes("escape");
        assert!(!outer.is_open());
        wait(cx, 200);
        cx.update(|window, cx| dialog.open(window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        assert!(!dialog.is_open());
        wait(cx, 200);
    }
}

#[gpui::test]
fn holding_escape_in_a_table_leaves_the_dialog_open(cx: &mut TestAppContext) {
    // Only a Mac sends such keys.
    if !cx.update(|cx| cx.platform_info().is_mac()) {
        return;
    }
    let (view, cx) = open(cx);
    let (dialog, table) = view.read_with(cx, |v, _| (v.dialog.clone(), v.table.clone()));
    cx.update(|window, cx| dialog.open(window, cx));
    cx.run_until_parked();
    let handle = cx.update(|_, cx| table.focus_handle(cx));
    focus(cx, &handle);
    cx.simulate_keystrokes("down shift-down");
    for ms in [400, 90, 90, 90] {
        cx.simulate_keystrokes("escape");
        assert!(dialog.is_open());
        wait(cx, ms);
    }
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("escape").unwrap(),
    });
    cx.simulate_keystrokes("escape");
    assert!(!dialog.is_open());
}

#[gpui::test]
fn focus_returns_past_every_area_the_menu_went_through(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (inner, field) = view.read_with(cx, |v, _| (v.inner.clone(), v.field.clone()));
    focus(cx, &field);
    let outside = bounds(cx, "outer").bottom_right() - point(px(10.), px(10.));
    let inside = bounds(cx, "inner").center();
    for spots in [[outside, inside], [inside, outside]] {
        for at in spots {
            right_click(cx, at);
        }
        cx.simulate_keystrokes("escape");
        assert!(!inner.is_open());
        assert!(cx.update(|window, _| field.is_focused(window)));
        wait(cx, 1_000);
    }
}
