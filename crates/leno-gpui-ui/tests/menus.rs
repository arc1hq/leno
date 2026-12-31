#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, FocusHandle, Focusable, KeyDownEvent, KeyUpEvent, Keystroke, LongPressEvent,
    Modifiers, MouseButton, Pixels, Point, Render, TestAppContext, TouchPhase, VisualTestContext,
    Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    ContextMenu, Menubar,
    dropdown::{Dropdown, Row, Selection},
    menubar, theme,
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Bars {
    area: Dropdown,
    bar: menubar::Model,
    field: FocusHandle,
    recent: Vec<&'static str>,
    wrap: bool,
    chosen: Vec<Vec<usize>>,
    disabled: bool,
    compact: bool,
    rtl: bool,
    edit: bool,
}

impl Bars {
    fn new(cx: &Context<Self>) -> Self {
        let rows = vec![
            Row::item("Cut"),
            Row::item("Copy"),
            Row::submenu("Share", vec![Row::item("Mail"), Row::item("Link")]),
            Row::item("Delete"),
        ];
        Self {
            area: Dropdown::new("clip", rows, cx),
            bar: menubar::Model::new("bar"),
            field: cx.focus_handle().tab_stop(true),
            recent: vec!["a.txt", "b.txt"],
            wrap: false,
            chosen: Vec::new(),
            disabled: false,
            compact: false,
            rtl: false,
            edit: true,
        }
    }
}

impl Render for Bars {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let recent = self.recent.iter().map(|&name| Row::item(name)).collect();
        let bar = Menubar::new(t, "bar", "Main")
            .rtl(self.rtl)
            .compact(self.compact)
            .disabled(self.disabled)
            .menu(
                "File",
                vec![Row::item("New"), Row::submenu("Open recent", recent)],
            )
            .menu_enabled("Edit", vec![Row::item("Undo")], self.edit)
            .menu(
                "View",
                vec![
                    Row::checkbox("Wrap lines", self.wrap),
                    Row::item("Full screen"),
                ],
            )
            .shortcut("New", "⌘N")
            .build(
                &self.bar,
                cx.listener(|this, event: &menubar::Selection, _, cx| {
                    let mut path = vec![event.menu];
                    path.extend(&event.path);
                    this.wrap ^= path == [2, 0];
                    this.chosen.push(path);
                    cx.notify();
                }),
                window,
                cx,
            );
        self.area = self.area.clone().rtl(self.rtl);
        let area = ContextMenu::new(t, "Clip")
            .disabled(self.disabled)
            .compact(self.compact)
            .shortcut("Copy", "⌘C")
            .danger("Delete")
            .build(
                div().id("area").w(px(260.)).h(px(140.)).p(px(20.)).child(
                    div()
                        .debug_selector(|| "field".into())
                        .id("field")
                        .size(px(20.))
                        .track_focus(&self.field),
                ),
                &self.area,
                cx.listener(|this, event: &Selection, _, _| this.chosen.push(event.path.clone())),
                window,
                cx,
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(40.))
            .child(bar)
            .child(area)
    }
}

type View = gpui::Entity<Bars>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Bars::new(cx));
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn bounds(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(name.to_owned().into_boxed_str()))
}

fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
}

fn left_click(cx: &mut VisualTestContext, name: &str) {
    let at = bounds(cx, name).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn chosen(view: &View, cx: &VisualTestContext) -> Vec<Vec<usize>> {
    view.read_with(cx, |v, _| v.chosen.clone())
}

fn focused(cx: &mut VisualTestContext, handle: &FocusHandle) -> bool {
    cx.update(|window, _| handle.is_focused(window))
}

fn area_focus(view: &View, cx: &mut VisualTestContext) -> FocusHandle {
    cx.update(|_, cx| view.read(cx).area.focus_handle(cx))
}

const SPOT: Point<Pixels> = Point {
    x: px(100.),
    y: px(120.),
};

#[gpui::test]
fn a_right_click_opens_at_the_pointer_and_another_moves_the_menu(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let menu = view.read_with(cx, |v, _| v.area.clone());
    right_click(cx, SPOT);
    assert!(menu.is_open());
    assert_eq!(bounds(cx, "clip:menu:0").unwrap().origin, SPOT);
    assert_eq!(menu.highlight(0), None, "the row under the pointer rests");
    cx.simulate_mouse_move(SPOT + point(px(8.), px(8.)), None, Modifiers::default());
    assert_eq!(menu.highlight(0), Some(0));
    let next = point(px(40.), px(90.));
    right_click(cx, next);
    assert!(menu.is_open());
    assert_eq!(bounds(cx, "clip:menu:0").unwrap().origin, next);
    assert_eq!(menu.highlight(0), None);
    let row = bounds(cx, "clip:item:0:3").unwrap().center();
    right_click(cx, row);
    assert_eq!(bounds(cx, "clip:menu:0").unwrap().origin, next);
    left_click(cx, "clip:item:0:1");
    assert!(!menu.is_open());
    assert_eq!(chosen(&view, cx), [vec![1]]);
}

#[gpui::test]
fn a_press_outside_the_menu_closes_it_inside_and_outside_the_area(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let menu = view.read_with(cx, |v, _| v.area.clone());
    right_click(cx, SPOT);
    cx.simulate_click(point(px(20.), px(80.)), Modifiers::default());
    assert!(!menu.is_open());
    right_click(cx, SPOT);
    right_click(cx, point(px(500.), px(400.)));
    assert!(!menu.is_open());
}

#[gpui::test]
fn the_keyboard_opens_the_menu_at_the_corner_of_the_focused_area(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let menu = view.read_with(cx, |v, _| v.area.clone());
    let area = area_focus(&view, cx);
    cx.update(|window, cx| area.focus(window, cx));
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("down");
    assert!(!menu.is_open(), "only the menu keys open it");
    for key in ["menu", "shift-f10"] {
        cx.simulate_keystrokes(key);
        let corner = bounds(cx, "clip").unwrap().origin;
        assert_eq!(bounds(cx, "clip:menu:0").unwrap().origin, corner);
        assert_eq!(menu.highlight(0), Some(0));
        cx.simulate_keystrokes("escape");
        assert!(!menu.is_open());
        assert!(focused(cx, &area));
    }
    cx.simulate_keystrokes("shift-f10 down down right down enter");
    assert_eq!(chosen(&view, cx), [vec![2, 1]]);
}

#[gpui::test]
fn focus_returns_to_where_it_was_inside_the_area(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let field = view.read_with(cx, |v, _| v.field.clone());
    let area = area_focus(&view, cx);
    let menu = view.read_with(cx, |v, _| v.area.clone());
    cx.update(|window, cx| field.focus(window, cx));
    for keys in ["escape", "enter"] {
        cx.simulate_keystrokes("shift-f10");
        assert!(menu.is_open() && focused(cx, &area));
        cx.simulate_keystrokes(keys);
        assert!(!menu.is_open());
        assert!(focused(cx, &field), "{keys}");
    }
    // Content that takes focus on the same press gets it back too.
    cx.update(Window::blur);
    let at = bounds(cx, "field").unwrap().center();
    right_click(cx, at);
    assert!(menu.is_open());
    cx.simulate_keystrokes("escape");
    assert!(focused(cx, &field));
    cx.simulate_keystrokes("shift-f10 tab");
    assert!(!menu.is_open());
    assert!(!focused(cx, &area));
}

#[gpui::test]
fn a_long_press_opens_the_menu(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let menu = view.read_with(cx, |v, _| v.area.clone());
    let press = |at| LongPressEvent {
        phase: TouchPhase::Started,
        start_position: at,
        position: at,
    };
    cx.simulate_event(press(point(px(500.), px(400.))));
    assert!(!menu.is_open());
    cx.simulate_event(press(SPOT));
    assert!(menu.is_open());
    assert_eq!(bounds(cx, "clip:menu:0").unwrap().origin, SPOT);
}

#[gpui::test]
fn the_menu_stays_in_the_window_and_mirrors(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_resize(size(px(300.), px(200.)));
    let at = point(px(250.), px(190.));
    right_click(cx, at);
    let menu = bounds(cx, "clip:menu:0").unwrap();
    assert_eq!(menu.bottom_right(), at, "it opens to the other side");
    cx.simulate_keystrokes("escape");
    cx.simulate_resize(size(px(600.), px(500.)));
    view.update(cx, |v, cx| {
        v.rtl = true;
        cx.notify();
    });
    let at = point(px(230.), px(120.));
    right_click(cx, at);
    assert_eq!(bounds(cx, "clip:menu:0").unwrap().top_right(), at);
    cx.simulate_keystrokes("escape shift-f10");
    let corner = bounds(cx, "clip").unwrap().top_right();
    assert_eq!(bounds(cx, "clip:menu:0").unwrap().top_right(), corner);
}

#[gpui::test]
fn a_menu_grows_until_the_window_is_full(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let rows = |count| (0..count).map(|_| Row::item("Row")).collect();
    for (count, scrolls) in [(12, false), (40, true)] {
        view.read_with(cx, |s, _| s.area.replace_rows(rows(count)));
        cx.run_until_parked();
        let at = bounds(cx, "clip").unwrap_or_default().center();
        right_click(cx, at);
        let menu = bounds(cx, "clip:menu:0").unwrap_or_default();
        let last = bounds(cx, &format!("clip:item:0:{}", count - 1)).unwrap_or_default();
        assert!(menu.size.height > px(240.));
        assert_eq!(last.bottom() > menu.bottom(), scrolls);
        cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn a_disabled_area_keeps_its_content_but_has_no_menu(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let menu = view.read_with(cx, |v, _| v.area.clone());
    right_click(cx, SPOT);
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!menu.is_open());
    right_click(cx, SPOT);
    assert!(!menu.is_open());
    left_click(cx, "field");
    let field = view.read_with(cx, |v, _| v.field.clone());
    assert!(focused(cx, &field));
}

#[gpui::test]
fn an_area_disabled_under_its_menu_gives_focus_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let field = view.read_with(cx, |v, _| v.field.clone());
    cx.update(|window, cx| field.focus(window, cx));
    cx.simulate_keystrokes("shift-f10");
    assert!(view.read_with(cx, |v, _| v.area.is_open()));
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(focused(cx, &field));
}

fn open_menu(view: &View, cx: &VisualTestContext) -> Option<usize> {
    view.read_with(cx, |v, _| v.bar.open())
}

/// The lit row of the menu that is open.
fn is_menu(cx: &mut VisualTestContext, at: usize, depth: usize) -> bool {
    bounds(cx, &format!("bar:{at}:menu:{depth}")).is_some()
}

#[gpui::test]
fn one_tab_stop_and_arrows_between_closed_menus(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let stop = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let bar = &view.read(cx).bar;
            (0..3).find(|at| bar.is_focus_visible(*at, window))
        })
    };
    cx.simulate_keystrokes("a");
    cx.update(Window::focus_next);
    cx.run_until_parked();
    assert_eq!(stop(cx), Some(0));
    cx.simulate_keystrokes("right");
    assert_eq!(stop(cx), Some(1));
    cx.simulate_keystrokes("end");
    assert_eq!(stop(cx), Some(2));
    cx.simulate_keystrokes("right");
    assert_eq!(stop(cx), Some(0), "it loops");
    cx.simulate_keystrokes("left");
    assert_eq!(stop(cx), Some(2));
    assert_eq!(open_menu(&view, cx), None);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    assert_eq!(stop(cx), None);
    cx.update(Window::focus_prev);
    cx.run_until_parked();
    assert_eq!(stop(cx), Some(2), "Tab returns to the last trigger");
    cx.simulate_keystrokes("home");
    view.update(cx, |v, cx| {
        v.edit = false;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("right");
    assert_eq!(stop(cx), Some(2), "a disabled menu is skipped");
}

#[gpui::test]
fn arrows_leave_a_submenu_at_its_edge(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("down down");
    assert_eq!(open_menu(&view, cx), Some(0));
    cx.simulate_keystrokes("right");
    assert!(is_menu(cx, 0, 1), "a submenu opens first");
    cx.simulate_keystrokes("left");
    assert!(is_menu(cx, 0, 0) && !is_menu(cx, 0, 1));
    cx.simulate_keystrokes("right right");
    assert_eq!(open_menu(&view, cx), Some(1), "past the end of the submenu");
    assert!(!is_menu(cx, 0, 0));
    cx.simulate_keystrokes("right");
    assert_eq!(open_menu(&view, cx), Some(2));
    cx.simulate_keystrokes("enter");
    assert_eq!(chosen(&view, cx), [vec![2, 0]], "the first row was lit");
    assert_eq!(open_menu(&view, cx), Some(2), "a check keeps the menu open");
    assert!(view.read_with(cx, |v, _| v.wrap));
    cx.simulate_keystrokes("left left");
    assert_eq!(open_menu(&view, cx), Some(0));
    cx.simulate_keystrokes("escape");
    assert_eq!(open_menu(&view, cx), None);
    cx.simulate_keystrokes("up");
    cx.simulate_keystrokes("right");
    assert!(is_menu(cx, 0, 1), "Up opens at the last row");
}

#[gpui::test]
fn the_pointer_switches_menus_only_while_one_is_open(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let hover = |cx: &mut VisualTestContext, name: &str| {
        let at = bounds(cx, name).unwrap().center();
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.run_until_parked();
    };
    hover(cx, "bar:1");
    assert_eq!(open_menu(&view, cx), None);
    left_click(cx, "bar:0");
    assert_eq!(open_menu(&view, cx), Some(0));
    hover(cx, "bar:2");
    assert_eq!(open_menu(&view, cx), Some(2));
    assert!(!is_menu(cx, 0, 0) && is_menu(cx, 2, 0));
    cx.simulate_keystrokes("down enter");
    assert_eq!(open_menu(&view, cx), Some(2));
    left_click(cx, "bar:2");
    assert_eq!(open_menu(&view, cx), None, "a second press closes it");
    left_click(cx, "bar:2");
    left_click(cx, "bar:0");
    assert_eq!(open_menu(&view, cx), Some(0), "the hover opened it first");
    cx.executor().advance_clock(Duration::from_millis(600));
    left_click(cx, "bar:0");
    assert_eq!(open_menu(&view, cx), None);
    left_click(cx, "bar:0");
    left_click(cx, "bar:0:item:0:0");
    assert_eq!(open_menu(&view, cx), None);
    assert_eq!(chosen(&view, cx), [vec![2, 0], vec![0, 0]]);
    hover(cx, "bar:1");
    assert_eq!(open_menu(&view, cx), None);
    left_click(cx, "bar:0");
    cx.simulate_click(point(px(500.), px(450.)), Modifiers::default());
    assert_eq!(open_menu(&view, cx), None);
}

#[gpui::test]
fn a_menu_starts_before_its_trigger_and_mirrors(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    for (compact, height) in [(false, 32.), (true, 28.)] {
        view.update(cx, |v, cx| {
            v.compact = compact;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(bounds(cx, "bar:0").unwrap().size.height, px(height - 4.));
    }
    left_click(cx, "bar:2");
    let (trigger, menu) = (
        bounds(cx, "bar:2").unwrap(),
        bounds(cx, "bar:2:menu:0").unwrap(),
    );
    assert_eq!(menu.left(), trigger.left() - px(4.));
    assert_eq!(menu.top(), trigger.bottom() + px(6.));
    cx.simulate_keystrokes("escape");
    view.update(cx, |v, cx| {
        v.rtl = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(bounds(cx, "bar:0").unwrap().left() > bounds(cx, "bar:2").unwrap().left());
    cx.simulate_keystrokes("home left");
    cx.simulate_keystrokes("down");
    assert_eq!(open_menu(&view, cx), Some(1), "Left moves ahead");
    cx.simulate_keystrokes("right down left");
    assert!(is_menu(cx, 0, 1), "Left opens a submenu");
    cx.simulate_keystrokes("right right");
    assert_eq!(open_menu(&view, cx), Some(2));
}

#[gpui::test]
fn changed_rows_close_a_menu_and_a_disabled_bar_does_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    left_click(cx, "bar:0");
    view.update(cx, |v, cx| {
        v.recent.push("c.txt");
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(open_menu(&view, cx), None);
    cx.simulate_keystrokes("down down right end enter");
    assert_eq!(chosen(&view, cx), [vec![0, 1, 2]]);
    left_click(cx, "bar:0");
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(open_menu(&view, cx), None);
    left_click(cx, "bar:0");
    assert_eq!(open_menu(&view, cx), None);
}

#[gpui::test]
fn disabling_the_focused_menu_moves_focus_along_the_bar(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("right down");
    assert_eq!(open_menu(&view, cx), Some(1));
    view.update(cx, |v, cx| {
        v.edit = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(open_menu(&view, cx), None);
    cx.simulate_keystrokes("down");
    assert_eq!(open_menu(&view, cx), Some(0));
}

#[gpui::test]
fn held_return_opens_once(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let keystroke = Keystroke::parse("enter").unwrap();
    for held in [false, true, true] {
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: held,
            prefer_character_input: false,
        });
        assert_eq!(open_menu(&view, cx), Some(0));
    }
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.executor().advance_clock(Duration::from_secs(1));
    assert_eq!(open_menu(&view, cx), Some(0));
    assert_eq!(chosen(&view, cx), [] as [std::vec::Vec<usize>; 0]);
}
