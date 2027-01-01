#![cfg(test)]

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Bounds, Context, Entity, FocusHandle, Modifiers, MouseButton, Pixels, Point, Render,
    ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase, VisualTestContext, Window,
    div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Drawer, Popup,
    drawer::{Side, SnapPoint, Snaps},
    primitives::Reason,
    theme,
};

const PEEK: SnapPoint = SnapPoint::Points(120.);
const HALF: SnapPoint = SnapPoint::Fraction(0.5);
const FULL: SnapPoint = SnapPoint::Fraction(1.);
const NONE: [SnapPoint; 0] = [];

struct Map {
    drawer: Popup,
    side: Side,
    motion: f32,
    lines: usize,
    points: Vec<SnapPoint>,
    clear: Option<SnapPoint>,
    refuse: bool,
    log: Rc<RefCell<Vec<SnapPoint>>>,
    pins: Rc<RefCell<usize>>,
    page: FocusHandle,
}

impl Render for Map {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (log, popup, refuse) = (self.log.clone(), self.drawer.clone(), self.refuse);
        let snaps = Snaps::new(self.points.clone()).on_change(move |point, window, cx| {
            log.borrow_mut().push(point);
            if refuse {
                popup.snap_to(HALF, window, cx);
            }
        });
        let snaps = match self.clear {
            Some(point) => snaps.modal_above(point),
            None => snaps,
        };
        let lines = (0..self.lines).map(|_| div().h(px(20.)).flex_none());
        let drawer = Drawer::new(
            theme(false).with_motion_scale(self.motion),
            "Places",
            "Places",
            "Near you.",
            "Done",
        )
        .side(self.side)
        .snaps(snaps)
        .content(div().children(lines))
        .build(&self.drawer.clone(), window, cx);
        let pins = self.pins.clone();
        div()
            .size_full()
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(drawer)
            .child(
                div()
                    .id("pin")
                    .debug_selector(|| "pin".into())
                    .absolute()
                    .top(px(40.))
                    .left(px(300.))
                    .size(px(20.))
                    .track_focus(&self.page)
                    .on_click(move |_, _, _| *pins.borrow_mut() += 1),
            )
    }
}

type View = Entity<Map>;

fn start(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Map {
        drawer: Popup::dialog("places", cx),
        side: Side::Bottom,
        motion: 0.,
        lines: 40,
        points: vec![PEEK, HALF, FULL],
        clear: None,
        refuse: false,
        log: Rc::default(),
        pins: Rc::default(),
        page: cx.focus_handle().tab_stop(true),
    });
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn popup(view: &View, cx: &VisualTestContext) -> Popup {
    view.read_with(cx, |v, _| v.drawer.clone())
}

fn show(view: &View, cx: &mut VisualTestContext) {
    let popup = popup(view, cx);
    cx.update(|window, cx| {
        popup.trigger_focus().focus(window, cx);
        popup.open(window, cx);
    });
    cx.run_until_parked();
    frame(cx, 2_000);
}

fn snap(view: &View, cx: &mut VisualTestContext, to: SnapPoint) {
    let popup = popup(view, cx);
    cx.update(|window, cx| popup.snap_to(to, window, cx));
    cx.run_until_parked();
    frame(cx, 2_000);
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Map)) {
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

fn panel(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds("places").unwrap()
}

fn height(cx: &mut VisualTestContext) -> f32 {
    panel(cx).size.height.as_f32()
}

fn log(view: &View, cx: &VisualTestContext) -> Vec<SnapPoint> {
    view.read_with(cx, |v, _| v.log.take())
}

fn is_open(view: &View, cx: &VisualTestContext) -> bool {
    popup(view, cx).is_open()
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
}

fn drag(cx: &mut VisualTestContext, at: Point<Pixels>, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn handle(cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.debug_bounds("places-handle").unwrap().center()
}

/// Drag the handle by `dy` and hold it there before letting go.
fn pull(cx: &mut VisualTestContext, by: Point<Pixels>) {
    let at = handle(cx);
    press(cx, at);
    drag(cx, at + by * 0.5, 50);
    drag(cx, at + by, 50);
    release(cx, at + by, 400);
    frame(cx, 2_000);
}

fn pan(cx: &mut VisualTestContext, at: Point<Pixels>, phase: TouchPhase, dy: f32) {
    cx.executor().advance_clock(Duration::from_millis(40));
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        touch_phase: phase,
        source: ScrollSource::Touch,
        ..ScrollEvent::default()
    });
    cx.run_until_parked();
}

fn scrolled(view: &View, cx: &VisualTestContext) -> f32 {
    popup(view, cx).snap_scroll().offset().y.as_f32()
}

/// What assistive technology reads, without line breaks.
fn spoken(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    let tree = cx.update(|window, _| window.debug_a11y_tree_json());
    tree.unwrap().split_whitespace().collect()
}

#[gpui::test]
fn every_side_opens_at_its_first_stop(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
        set(&view, cx, |v| v.side = side);
        show(&view, cx);
        let panel = panel(cx);
        let grip = handle(cx);
        match side {
            Side::Bottom => {
                assert_eq!(
                    panel,
                    Bounds::new(point(px(0.), px(380.)), size(px(600.), px(120.)))
                );
                assert!(grip.y < px(400.));
            }
            Side::Top => {
                assert_eq!(
                    panel,
                    Bounds::new(point(px(0.), px(0.)), size(px(600.), px(120.)))
                );
                assert!(grip.y > px(100.) && grip.y < px(120.));
            }
            Side::Left => {
                assert_eq!(
                    panel,
                    Bounds::new(point(px(0.), px(0.)), size(px(120.), px(500.)))
                );
                assert!(grip.x > px(100.) && grip.x < px(120.));
            }
            Side::Right => {
                assert_eq!(
                    panel,
                    Bounds::new(point(px(480.), px(0.)), size(px(120.), px(500.)))
                );
                assert!(grip.x < px(500.));
            }
        }
        assert_eq!(popup(&view, cx).snap_point(), Some(PEEK));
        // Away from the edge makes it larger on every side.
        let toward = match side {
            Side::Bottom => point(px(0.), px(-120.)),
            Side::Top => point(px(0.), px(120.)),
            Side::Left => point(px(150.), px(0.)),
            Side::Right => point(px(-150.), px(0.)),
        };
        pull(cx, toward);
        assert_eq!(log(&view, cx), [HALF], "{side:?}");
        let key = match side {
            Side::Bottom => "down",
            Side::Top => "up",
            Side::Left => "left",
            Side::Right => "right",
        };
        cx.simulate_keystrokes(key);
        assert_eq!(log(&view, cx), [PEEK], "{side:?}");
        cx.simulate_keystrokes("escape");
        frame(cx, 2_000);
        assert!(!is_open(&view, cx));
    }
}

#[gpui::test]
fn the_content_size_is_a_stop(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| {
        v.points = vec![SnapPoint::Content, FULL];
        v.lines = 2;
    });
    show(&view, cx);
    let short = height(cx);
    assert!(short > 100. && short < 300., "{short}");
    set(&view, cx, |v| v.lines = 4);
    frame(cx, 2_000);
    assert!((height(cx) - short - 40.).abs() < 0.1);
    // Content taller than the window shares a stop with the full height.
    set(&view, cx, |v| v.lines = 60);
    frame(cx, 2_000);
    assert!((height(cx) - 404.).abs() < 0.1);
    assert_eq!(popup(&view, cx).snap_point(), Some(SnapPoint::Content));
    assert_eq!(log(&view, cx), NONE);
    set(&view, cx, |v| {
        v.side = Side::Right;
        v.points = vec![SnapPoint::Content];
    });
    frame(cx, 2_000);
    assert_eq!(panel(cx).size.width, px(384.));
}

#[gpui::test]
fn a_drag_lands_on_a_stop_and_a_flick_moves_on(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    show(&view, cx);
    let at = handle(cx);
    press(cx, at);
    drag(cx, at - point(px(0.), px(100.)), 50);
    assert!((height(cx) - 220.).abs() < 0.1);
    release(cx, at - point(px(0.), px(100.)), 400);
    assert!((height(cx) - 250.).abs() < 0.1);
    assert_eq!(log(&view, cx), [HALF]);
    // A short, fast move goes to the next stop.
    let at = handle(cx);
    press(cx, at);
    drag(cx, at - point(px(0.), px(20.)), 20);
    drag(cx, at - point(px(0.), px(50.)), 20);
    release(cx, at - point(px(0.), px(50.)), 1);
    frame(cx, 2_000);
    assert!((height(cx) - 404.).abs() < 0.1);
    assert_eq!(log(&view, cx), [FULL]);
    // Past the largest stop it resists.
    let at = handle(cx);
    press(cx, at);
    drag(cx, at - point(px(0.), px(80.)), 50);
    let over = height(cx);
    assert!(over > 404. && over < 428., "{over}");
    release(cx, at - point(px(0.), px(80.)), 400);
    assert_eq!(log(&view, cx), NONE);
    pull(cx, point(px(0.), px(370.)));
    assert!(!is_open(&view, cx));
    assert_eq!(popup(&view, cx).reason(), Reason::Swipe);
    assert!(cx.debug_bounds("places").is_none());
    let trigger = popup(&view, cx).trigger_focus().clone();
    assert!(cx.update(|window, _| trigger.is_focused(window)));
    // It starts over the next time.
    show(&view, cx);
    assert_eq!(popup(&view, cx).snap_point(), Some(PEEK));
}

#[gpui::test]
fn the_app_can_refuse_and_choose(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| v.refuse = true);
    snap(&view, cx, HALF);
    show(&view, cx);
    assert!((height(cx) - 250.).abs() < 0.1, "named before it opened");
    pull(cx, point(px(0.), px(-150.)));
    assert_eq!(log(&view, cx), [FULL]);
    assert!((height(cx) - 250.).abs() < 0.1);
    snap(&view, cx, PEEK);
    assert!((height(cx) - 120.).abs() < 0.1);
    assert_eq!(log(&view, cx), NONE);
}

#[gpui::test]
fn the_handle_resizes_it_from_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    show(&view, cx);
    let focus = popup(&view, cx).handle_focus().clone();
    assert!(cx.update(|window, _| focus.is_focused(window)));
    let said = spoken(cx);
    assert!(said.contains("24%"), "{said}");
    assert!(said.to_lowercase().contains("slider"), "{said}");
    assert!(said.contains("\"Places\""), "{said}");
    cx.simulate_keystrokes("up");
    assert!((height(cx) - 250.).abs() < 0.1);
    assert!(spoken(cx).contains("50%"));
    cx.simulate_keystrokes("up up");
    assert!((height(cx) - 404.).abs() < 0.1);
    assert_eq!(log(&view, cx), [HALF, FULL]);
    cx.simulate_keystrokes("home");
    assert!((height(cx) - 120.).abs() < 0.1);
    cx.simulate_keystrokes("end down left");
    assert_eq!(log(&view, cx), [PEEK, FULL, HALF]);
    for _ in 0..2 {
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
    }
    assert_eq!(log(&view, cx), [FULL, PEEK], "a press goes around");
    assert!(cx.update(|window, _| focus.is_focused(window)));
    let at = handle(cx);
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(log(&view, cx), [HALF]);
}

#[gpui::test]
fn escape_puts_a_drag_back_and_then_closes(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    show(&view, cx);
    let at = handle(cx);
    press(cx, at);
    drag(cx, at - point(px(0.), px(140.)), 50);
    cx.simulate_keystrokes("escape");
    assert!(is_open(&view, cx));
    assert!((height(cx) - 120.).abs() < 0.1);
    drag(cx, at - point(px(0.), px(150.)), 50);
    release(cx, at - point(px(0.), px(150.)), 50);
    assert!((height(cx) - 120.).abs() < 0.1);
    frame(cx, 1_000);
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&view, cx));
    assert_eq!(log(&view, cx), NONE);
}

#[gpui::test]
fn the_page_stays_usable_at_low_stops(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| v.clear = Some(HALF));
    show(&view, cx);
    let pins = view.read_with(cx, |v, _| v.pins.clone());
    let page = view.read_with(cx, |v, _| v.page.clone());
    let pin = cx.debug_bounds("pin").unwrap().center();
    assert!(popup(&view, cx).is_page_usable());
    cx.simulate_click(pin, Modifiers::default());
    assert_eq!(*pins.borrow(), 1);
    assert!(is_open(&view, cx));
    assert!(cx.update(|window, _| page.is_focused(window)));
    // Growing past that point takes focus in and covers the page.
    snap(&view, cx, FULL);
    let focus = popup(&view, cx).handle_focus().clone();
    assert!(cx.update(|window, _| focus.is_focused(window)));
    for _ in 0..4 {
        cx.simulate_keystrokes("tab");
        assert!(!cx.update(|window, _| page.is_focused(window)));
    }
    snap(&view, cx, HALF);
    assert!(is_open(&view, cx));
    let mut reached = false;
    for _ in 0..4 {
        cx.simulate_keystrokes("tab");
        reached |= cx.update(|window, _| page.is_focused(window));
    }
    assert!(reached, "Tab leaves the drawer");
    assert!(is_open(&view, cx));
    snap(&view, cx, FULL);
    cx.simulate_click(pin, Modifiers::default());
    assert_eq!(*pins.borrow(), 1);
    assert!(!is_open(&view, cx), "a press on the backdrop closes it");
}

#[gpui::test]
fn closing_leaves_focus_on_the_usable_page(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| v.clear = Some(HALF));
    show(&view, cx);
    let page = view.read_with(cx, |v, _| v.page.clone());
    cx.update(|window, cx| page.focus(window, cx));
    cx.run_until_parked();
    let popup = popup(&view, cx);
    cx.update(|window, cx| popup.close(window, cx));
    frame(cx, 2_000);
    assert!(cx.debug_bounds("places").is_none());
    assert!(cx.update(|window, _| page.is_focused(window)));
}

#[gpui::test]
fn a_touch_scrolls_the_content_first(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    snap(&view, cx, HALF);
    show(&view, cx);
    let at = cx.debug_bounds("places-body").unwrap().center();
    pan(cx, at, TouchPhase::Started, -50.);
    pan(cx, at, TouchPhase::Moved, -10.);
    assert!((height(cx) - 250.).abs() < 0.1);
    assert!((scrolled(&view, cx) + 60.).abs() < 0.1);
    pan(cx, at, TouchPhase::Moved, 60.);
    assert!(scrolled(&view, cx).abs() < 0.1);
    assert!((height(cx) - 250.).abs() < 0.1);
    // The content is at its start, so the same finger now moves the drawer.
    pan(cx, at, TouchPhase::Moved, 60.);
    pan(cx, at, TouchPhase::Moved, 40.);
    assert!((height(cx) - 150.).abs() < 0.1, "{}", height(cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    pan(cx, at, TouchPhase::Ended, 0.);
    frame(cx, 2_000);
    assert_eq!(log(&view, cx), [PEEK]);
    // What is left of the speed does not scroll.
    pan(cx, at, TouchPhase::Moved, -30.);
    pan(cx, at, TouchPhase::Ended, 0.);
    assert!(scrolled(&view, cx).abs() < 0.1);
    // A wheel only scrolls.
    let header = cx.debug_bounds("places-header").unwrap().center();
    cx.simulate_event(ScrollEvent {
        position: header,
        delta: ScrollDelta::Pixels(point(px(0.), px(90.))),
        ..ScrollEvent::default()
    });
    assert!((height(cx) - 120.).abs() < 0.1);
}

#[gpui::test]
fn content_that_fits_moves_it_both_ways(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| v.lines = 1);
    snap(&view, cx, HALF);
    show(&view, cx);
    let at = cx.debug_bounds("places-body").unwrap().center();
    pan(cx, at, TouchPhase::Started, -60.);
    pan(cx, at, TouchPhase::Moved, -60.);
    assert!((height(cx) - 370.).abs() < 0.1);
    pan(cx, at, TouchPhase::Cancelled, 0.);
    assert!((height(cx) - 250.).abs() < 0.1);
    assert_eq!(log(&view, cx), NONE);
}

#[gpui::test]
fn a_resize_keeps_the_stop_and_a_lost_one_moves_to_the_nearest(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| v.motion = 1.);
    snap(&view, cx, HALF);
    show(&view, cx);
    frame(cx, 2_000);
    cx.simulate_resize(size(px(600.), px(800.)));
    cx.run_until_parked();
    assert!(
        (height(cx) - 400.).abs() < 0.1,
        "follows the window at once"
    );
    assert_eq!(log(&view, cx), NONE);
    set(&view, cx, |v| {
        v.points = vec![PEEK, SnapPoint::Points(450.)];
    });
    for _ in 0..3 {
        frame(cx, 1_000);
    }
    assert!((height(cx) - 450.).abs() < 0.5, "{}", height(cx));
    assert_eq!(log(&view, cx), [SnapPoint::Points(450.)]);
    // The stop in use goes away during a drag.
    let at = handle(cx);
    press(cx, at);
    drag(cx, at + point(px(0.), px(20.)), 50);
    set(&view, cx, |v| v.points = vec![PEEK]);
    drag(cx, at + point(px(0.), px(30.)), 50);
    release(cx, at + point(px(0.), px(30.)), 400);
    for _ in 0..3 {
        frame(cx, 1_000);
    }
    assert!((height(cx) - 120.).abs() < 0.5, "{}", height(cx));
    assert!(is_open(&view, cx));
}

#[gpui::test]
fn it_moves_on_springs_and_can_be_caught(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    set(&view, cx, |v| v.motion = 1.);
    let popup = popup(&view, cx);
    cx.update(|window, cx| popup.open(window, cx));
    cx.run_until_parked();
    frame(cx, 80);
    let top = panel(cx).top();
    assert!(top > px(381.) && top < px(499.), "{top:?}");
    let at = handle(cx);
    press(cx, at);
    drag(cx, at - point(px(0.), px(50.)), 50);
    assert!((panel(cx).top() - top + px(50.)).abs() < px(0.5));
    release(cx, at - point(px(0.), px(50.)), 400);
    for _ in 0..3 {
        frame(cx, 1_000);
    }
    assert!((height(cx) - 120.).abs() < 0.5);
    cx.update(|window, cx| popup.close(window, cx));
    frame(cx, 50);
    assert!(panel(cx).top() > px(380.));
    for _ in 0..3 {
        frame(cx, 1_000);
    }
    assert!(cx.debug_bounds("places").is_none());
}

#[gpui::test]
fn a_drawer_that_must_stay_settles_on_its_smallest_stop(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    snap(&view, cx, HALF);
    popup(&view, cx).set_dismissible(false);
    show(&view, cx);
    let at = handle(cx);
    press(cx, at);
    drag(cx, at + point(px(0.), px(240.)), 100);
    assert!(height(cx) > 90., "{}", height(cx));
    release(cx, at + point(px(0.), px(240.)), 400);
    frame(cx, 2_000);
    assert!(is_open(&view, cx));
    assert!((height(cx) - 120.).abs() < 0.1);
    assert_eq!(log(&view, cx), [PEEK]);
}

#[gpui::test]
fn the_actions_stay_at_the_bottom_below_short_content(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
        set(&view, cx, |v| {
            v.side = side;
            v.lines = 2;
        });
        show(&view, cx);
        snap(&view, cx, FULL);
        let (panel, actions) = (panel(cx), cx.debug_bounds("places-actions").unwrap());
        // At the top the handle lies below the actions.
        let end = if side == Side::Top {
            cx.debug_bounds("places-handle").unwrap().top()
        } else {
            panel.bottom()
        };
        assert_eq!(actions.bottom(), end, "{side:?}");
        let content = cx.debug_bounds("places-body").unwrap();
        assert!(actions.top() > content.bottom() + px(50.), "{side:?}");
        let popup = popup(&view, cx);
        cx.update(|window, cx| popup.close(window, cx));
        frame(cx, 2_000);
    }
}
