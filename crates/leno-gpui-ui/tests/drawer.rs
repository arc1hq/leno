#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Entity, FocusHandle, Modifiers, MouseButton, Pixels, Point, Render,
    TestAppContext, TouchDragEvent, TouchPhase, VisualTestContext, Window, div, point, prelude::*,
    px, size,
};
use leno_gpui_ui::{
    Drawer, Menu, Popup,
    drawer::Side,
    dropdown::{Dropdown, Row},
    primitives::Reason,
    theme,
};

struct Files {
    drawer: Popup,
    menu: Dropdown,
    side: Side,
    motion: f32,
    compact: bool,
    disabled: bool,
    lines: usize,
    shown: bool,
    field: FocusHandle,
}

impl Render for Files {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(self.motion);
        let menu = Menu::new(t, "Sort").build(&self.menu, |_, _, _| {}, window, cx);
        let lines = (0..self.lines).map(|_| div().h(px(20.)).flex_none());
        let content = div()
            .child(menu)
            .child(div().id("field").size(px(20.)).track_focus(&self.field))
            .children(lines);
        if !self.shown {
            return div().size_full();
        }
        let drawer = Drawer::new(t, "Filters", "Filters", "Choose files.", "Done")
            .side(self.side)
            .compact(self.compact)
            .disabled(self.disabled)
            .content(content)
            .build(&self.drawer.clone(), window, cx);
        div()
            .size_full()
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(drawer)
    }
}

type View = Entity<Files>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Files {
        drawer: Popup::dialog("filters", cx),
        menu: Dropdown::new("sort", vec![Row::item("Name"), Row::item("Size")], cx),
        side: Side::Bottom,
        motion: 0.,
        compact: false,
        disabled: false,
        lines: 3,
        shown: true,
        field: cx.focus_handle().tab_stop(true),
    });
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(name)
}

fn is_open(view: &View, cx: &VisualTestContext) -> bool {
    view.read_with(cx, |v, _| v.drawer.is_open())
}

fn show(view: &View, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let popup = view.read_with(cx, |v, _| v.drawer.clone());
    cx.update(|window, cx| {
        popup.trigger_focus().focus(window, cx);
        popup.open(window, cx);
    });
    cx.run_until_parked();
    frame(cx, 1_000);
    bounds(cx, "filters").unwrap()
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Files)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn frame(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(Window::simulate_next_frame);
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
}

fn drag(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn every_side_sits_on_its_edge(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let viewport = size(px(600.), px(500.));
    for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
        set(&view, cx, |v| v.side = side);
        let panel = show(&view, cx);
        match side {
            Side::Bottom => assert_eq!(panel.bottom(), viewport.height),
            Side::Top => assert_eq!(panel.top(), px(0.)),
            Side::Left => assert_eq!(panel.left(), px(0.)),
            Side::Right => assert_eq!(panel.right(), viewport.width),
        }
        let handle = bounds(cx, "filters-handle");
        if matches!(side, Side::Top | Side::Bottom) {
            assert_eq!(panel.size.width, viewport.width);
            assert!(panel.size.height < px(300.), "it follows its content");
            assert!(handle.is_some());
        } else {
            assert_eq!(panel.size.height, viewport.height);
            assert_eq!(panel.size.width, px(384.));
            assert!(handle.is_none());
        }
        cx.simulate_keystrokes("escape");
        assert!(!is_open(&view, cx));
        frame(cx, 1_000);
        assert!(bounds(cx, "filters").is_none());
    }
}

#[gpui::test]
fn it_leaves_room_and_scrolls_inside(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.lines = 60);
    let panel = show(&view, cx);
    assert_eq!(panel.top(), px(96.));
    let actions = bounds(cx, "filters-body").unwrap();
    assert!(actions.bottom() < panel.bottom());
    // Resize with it open, down to a window that is too small.
    cx.simulate_resize(size(px(200.), px(120.)));
    cx.run_until_parked();
    let panel = bounds(cx, "filters").unwrap();
    assert_eq!(panel.bottom(), px(120.));
    assert_eq!(panel.top(), px(60.));
    set(&view, cx, |v| v.side = Side::Right);
    let panel = bounds(cx, "filters").unwrap();
    assert_eq!(panel.size.width, px(150.));
    assert_eq!(panel.right(), px(200.));
}

#[gpui::test]
fn it_traps_focus_and_returns_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    show(&view, cx);
    let popup = view.read_with(cx, |v, _| v.drawer.clone());
    let field = view.read_with(cx, |v, _| v.field.clone());
    cx.update(|window, _| assert!(popup.close_focus().is_focused(window)));
    cx.simulate_keystrokes("tab tab");
    cx.update(|window, _| assert!(field.is_focused(window)));
    cx.simulate_keystrokes("tab");
    cx.update(|window, _| assert!(popup.close_focus().is_focused(window)));
    cx.simulate_keystrokes("escape");
    cx.update(|window, _| assert!(popup.trigger_focus().is_focused(window)));
    show(&view, cx);
    cx.simulate_click(point(px(300.), px(20.)), Modifiers::default());
    assert!(!is_open(&view, cx), "a press on the scrim closes it");
    cx.update(|window, _| assert!(popup.trigger_focus().is_focused(window)));
}

#[gpui::test]
fn a_drag_past_half_way_closes_it_and_a_shorter_one_springs_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let panel = show(&view, cx);
    let at = bounds(cx, "filters-handle").unwrap().center();
    let by = |y: f32| at + point(px(0.), px(y));
    press(cx, at);
    drag(cx, by(60.));
    assert_eq!(bounds(cx, "filters").unwrap().top(), panel.top() + px(60.));
    // Out of the window and back.
    drag(cx, by(2_000.));
    assert!(is_open(&view, cx));
    drag(cx, by(50.));
    frame(cx, 300);
    release(cx, by(50.));
    frame(cx, 1_000);
    assert!(is_open(&view, cx));
    assert_eq!(bounds(cx, "filters").unwrap(), panel);
    let at = bounds(cx, "filters-header").unwrap().center();
    press(cx, at);
    let far = at + point(px(0.), panel.size.height * 0.6);
    for step in 1..=10u8 {
        frame(cx, 100);
        drag(cx, at + (far - at) * (f32::from(step) / 10.));
    }
    frame(cx, 300);
    release(cx, far);
    assert!(!is_open(&view, cx));
    view.read_with(cx, |v, _| assert_eq!(v.drawer.reason(), Reason::Swipe));
    let popup = view.read_with(cx, |v, _| v.drawer.clone());
    cx.update(|window, _| assert!(popup.trigger_focus().is_focused(window)));
}

#[gpui::test]
fn a_flick_closes_it_and_a_drag_away_from_the_edge_resists(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.side = Side::Left);
    let panel = show(&view, cx);
    let at = bounds(cx, "filters-header").unwrap().center();
    press(cx, at);
    drag(cx, at + point(px(100.), px(0.)));
    assert_eq!(
        bounds(cx, "filters").unwrap().left(),
        panel.left() + px(10.)
    );
    release(cx, at + point(px(100.), px(0.)));
    frame(cx, 1_000);
    assert!(is_open(&view, cx));
    press(cx, at);
    for step in 1..=4u8 {
        frame(cx, 16);
        drag(cx, at - point(px(f32::from(step) * 16.), px(0.)));
    }
    release(cx, at - point(px(64.), px(0.)));
    assert!(!is_open(&view, cx), "a flick needs little travel");
}

#[gpui::test]
fn a_press_or_a_scroll_in_the_content_does_not_drag_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let panel = show(&view, cx);
    let at = bounds(cx, "filters-body").unwrap().center();
    press(cx, at);
    drag(cx, at + point(px(0.), px(200.)));
    assert_eq!(bounds(cx, "filters").unwrap(), panel);
    release(cx, at + point(px(0.), px(200.)));
    assert!(is_open(&view, cx));
}

#[gpui::test]
fn escape_during_a_drag_closes_it_and_a_touch_drags_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    show(&view, cx);
    let at = bounds(cx, "filters-handle").unwrap().center();
    press(cx, at);
    drag(cx, at + point(px(0.), px(40.)));
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&view, cx));
    release(cx, at);
    let panel = show(&view, cx);
    let touch = |phase, y: f32| TouchDragEvent {
        phase,
        start_position: at,
        position: at + point(px(0.), px(y)),
    };
    cx.simulate_event(touch(TouchPhase::Started, 0.));
    cx.simulate_event(touch(TouchPhase::Moved, 80.));
    assert_eq!(bounds(cx, "filters").unwrap().top(), panel.top() + px(80.));
    cx.simulate_event(touch(TouchPhase::Cancelled, 80.));
    frame(cx, 1_000);
    assert_eq!(bounds(cx, "filters").unwrap(), panel);
    cx.simulate_event(touch(TouchPhase::Started, 0.));
    cx.simulate_event(touch(TouchPhase::Moved, 200.));
    cx.simulate_event(touch(TouchPhase::Ended, 200.));
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn it_slides_with_motion_and_can_be_caught(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.motion = 1.);
    let popup = view.read_with(cx, |v, _| v.drawer.clone());
    cx.update(|window, cx| popup.open(window, cx));
    cx.run_until_parked();
    let start = bounds(cx, "filters").unwrap();
    assert!(start.top() >= px(499.), "it starts outside the window");
    frame(cx, 60);
    let moving = bounds(cx, "filters").unwrap();
    assert!(moving.top() < start.top());
    let at = bounds(cx, "filters-handle").unwrap().center();
    press(cx, at);
    frame(cx, 500);
    let held = bounds(cx, "filters").unwrap().top();
    assert_eq!(held, bounds(cx, "filters").unwrap().top());
    release(cx, at);
    frame(cx, 1_000);
    frame(cx, 1_000);
    assert_eq!(bounds(cx, "filters").unwrap().bottom(), px(500.));
    cx.simulate_keystrokes("escape");
    frame(cx, 40);
    let leaving = bounds(cx, "filters").unwrap();
    assert!(leaving.bottom() > px(500.));
    // Reopen on the way out.
    cx.update(|window, cx| popup.open(window, cx));
    frame(cx, 1_000);
    frame(cx, 1_000);
    assert_eq!(bounds(cx, "filters").unwrap().bottom(), px(500.));
    cx.simulate_keystrokes("escape");
    frame(cx, 1_000);
    frame(cx, 16);
    assert!(bounds(cx, "filters").is_none());
}

#[gpui::test]
fn a_menu_inside_it_and_a_disabled_trigger(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    show(&view, cx);
    let sort = bounds(cx, "sort").unwrap().center();
    cx.simulate_click(sort, Modifiers::default());
    cx.run_until_parked();
    let row = bounds(cx, "sort:item:0:1").unwrap().center();
    cx.simulate_click(row, Modifiers::default());
    assert!(is_open(&view, cx));
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("escape");
    assert!(is_open(&view, cx), "Escape closes the menu first");
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&view, cx));
    set(&view, cx, |v| {
        v.disabled = true;
        v.compact = true;
    });
    cx.simulate_click(point(px(20.), px(10.)), Modifiers::default());
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn a_drawer_that_must_stay_springs_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let popup = view.read_with(cx, |v, _| v.drawer.clone());
    popup.set_dismissible(false);
    let panel = show(&view, cx);
    let at = bounds(cx, "filters-handle").unwrap().center();
    press(cx, at);
    drag(cx, at + point(px(0.), px(200.)));
    release(cx, at + point(px(0.), px(200.)));
    frame(cx, 1_000);
    assert!(is_open(&view, cx));
    assert_eq!(bounds(cx, "filters").unwrap(), panel);
}

#[gpui::test]
fn a_drawer_that_closed_with_its_page_does_not_slide_out_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.motion = 1.);
    show(&view, cx);
    let popup = view.read_with(cx, |v, _| v.drawer.clone());
    view.update(cx, |v, cx| {
        v.shown = false;
        cx.notify();
    });
    cx.update(|window, cx| popup.close(window, cx));
    cx.run_until_parked();
    assert!(!is_open(&view, cx) && bounds(cx, "filters").is_none());
    frame(cx, 5_000);
    set(&view, cx, |v| v.shown = true);
    assert!(bounds(cx, "filters").is_none());
}
