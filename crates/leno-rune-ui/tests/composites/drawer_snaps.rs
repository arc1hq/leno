use crate::support::{center, click, close, focused, node, press, rect, space};
use leno_rune::Reason;
use leno_rune::overlay;
use leno_rune_ui::{
    ButtonKind, Controls, Drawer, Theme,
    drawer::{Model, Side, SnapPoint, Snaps, model},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Runtime, TouchPhase, col, el, rune_a11y::Role};

const PEEK: SnapPoint = SnapPoint::Points(120.0);
const HALF: SnapPoint = SnapPoint::Fraction(0.5);
const FULL: SnapPoint = SnapPoint::Fraction(1.0);
const NONE: [SnapPoint; 0] = [];

struct App {
    style: Theme,
    drawer: Model,
    side: Side,
    rtl: bool,
    rows: usize,
    points: Vec<SnapPoint>,
    clear: Option<SnapPoint>,
    refuse: bool,
    log: Vec<SnapPoint>,
    pins: usize,
}

fn drawer(s: &mut App) -> &mut Model {
    &mut s.drawer
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let rows = (0..s.rows).map(|i| el().key(format!("row-{i}")).w_full().h(20.0));
    let snaps = Snaps::new(s.points.clone()).on_change(|s: &mut App, point, tx| {
        s.log.push(point);
        if s.refuse {
            s.drawer.snap_to(HALF, tx);
        }
    });
    let snaps = match s.clear {
        Some(point) => snaps.modal_above(point),
        None => snaps,
    };
    let places = Drawer::new(s.style, "Places", "Places", "Near you.", "Done")
        .side(s.side)
        .snaps(snaps)
        .content(col().w_full().children(rows))
        .build(&s.drawer, drawer);
    let pin = ui.button("pin", "Pin", ButtonKind::Outline, |s: &mut App, _| {
        s.pins += 1;
    });
    let page = col()
        .w_full()
        .h_full()
        .items_center()
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(places)
        .child(pin);
    overlay::root(page)
}

fn closed(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        drawer: model("places"),
        side: Side::Bottom,
        rtl: false,
        rows: 40,
        points: vec![PEEK, HALF, FULL],
        clear: None,
        refuse: false,
        log: Vec::new(),
        pins: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (600.0, 500.0), Env::default());
    rt.frame(0.0);
    rt
}

fn opened(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut rt = closed(setup);
    click(&mut rt, "places-trigger");
    settle(&mut rt);
    assert!(rt.state.drawer.is_open());
    rt
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..4 {
        rt.frame(0.0);
    }
}

fn snap(rt: &mut Runtime<App>, to: SnapPoint) {
    rt.update(|s, tx| s.drawer.snap_to(to, tx));
    settle(rt);
}

fn height(rt: &Runtime<App>) -> f32 {
    rect(rt, "places")[3]
}

fn log(rt: &mut Runtime<App>) -> Vec<SnapPoint> {
    std::mem::take(&mut rt.state.log)
}

fn shade(rt: &Runtime<App>) -> f32 {
    rt.presented("places-backdrop").map_or(0.0, |(_, o)| o)
}

/// Drag the handle and stay there.
fn pull(rt: &mut Runtime<App>, (dx, dy): (f32, f32), step: f64) -> (f32, f32) {
    let (x, y) = center(rt, "places-handle");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for i in 1_u8..=10 {
        let part = f32::from(i) / 10.0;
        rt.pointer_move(x + dx * part, y + dy * part);
        rt.frame(step);
    }
    (x + dx, y + dy)
}

/// Drag the handle and let go at rest.
fn move_by(rt: &mut Runtime<App>, by: (f32, f32)) {
    let (x, y) = pull(rt, by, 0.05);
    rt.frame(0.4);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

#[test]
fn every_side_opens_at_its_first_stop_and_resizes() {
    for (side, rtl) in [
        (Side::Bottom, false),
        (Side::Top, false),
        (Side::Left, false),
        (Side::Left, true),
        (Side::Right, false),
        (Side::Right, true),
    ] {
        let mut rt = opened(|s| (s.side, s.rtl) = (side, rtl));
        let (expected, away, key) = match side {
            Side::Bottom => ([0.0, 380.0, 600.0, 120.0], (0.0, -120.0), Key::Down),
            Side::Top => ([0.0, 0.0, 600.0, 120.0], (0.0, 120.0), Key::Up),
            Side::Left => ([0.0, 0.0, 120.0, 500.0], (150.0, 0.0), Key::Left),
            Side::Right => ([480.0, 0.0, 120.0, 500.0], (-150.0, 0.0), Key::Right),
        };
        let panel = rect(&rt, "places");
        assert!(
            panel.iter().zip(expected).all(|(a, b)| close(*a, b)),
            "{side:?} {panel:?}"
        );
        let (x, y) = center(&rt, "places-handle");
        match side {
            Side::Bottom => assert!(y < 395.0),
            Side::Top => assert!(y > 105.0 && y < 120.0),
            Side::Left => assert!(x > 105.0 && x < 120.0, "{x}"),
            Side::Right => assert!(x > 480.0 && x < 495.0, "{x}"),
        }
        assert_eq!(rt.state.drawer.snap_point(), Some(PEEK));
        move_by(&mut rt, away);
        assert_eq!(log(&mut rt), [HALF], "{side:?}");
        press(&mut rt, key);
        assert_eq!(log(&mut rt), [PEEK], "{side:?}");
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    }
}

#[test]
fn the_content_size_is_a_stop() {
    let mut rt = opened(|s| {
        s.points = vec![SnapPoint::Content, FULL];
        s.rows = 2;
    });
    let short = height(&rt);
    assert!(short > 100.0 && short < 300.0, "{short}");
    let [_, y, _, h] = rect(&rt, "places-close");
    assert!(y + h <= 500.0 && y + h > 470.0, "all of it fits");
    rt.update(|s, _| s.rows = 4);
    settle(&mut rt);
    assert!(close(height(&rt), short + 40.0), "{}", height(&rt));
    rt.update(|s, _| s.rows = 60);
    settle(&mut rt);
    let room = theme(false).metrics.drawer.room;
    assert!(close(height(&rt), 500.0 - room));
    assert_eq!(rt.state.drawer.snap_point(), Some(SnapPoint::Content));
    assert_eq!(log(&mut rt), NONE);
    let rt = opened(|s| (s.side, s.points) = (Side::Right, vec![SnapPoint::Content]));
    let width = theme(false).metrics.drawer.width;
    assert!(close(rect(&rt, "places")[2], width));
}

#[test]
fn a_drag_lands_on_a_stop_and_a_flick_moves_on() {
    let mut rt = opened(|_| {});
    let (x, y) = pull(&mut rt, (0.0, -100.0), 0.05);
    assert!(rt.state.drawer.dragging());
    assert!(close(height(&rt), 220.0), "{}", height(&rt));
    rt.frame(0.4);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(close(height(&rt), 250.0));
    assert_eq!(log(&mut rt), [HALF]);
    let (x, y) = pull(&mut rt, (0.0, -50.0), 0.004);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(close(height(&rt), 404.0), "{}", height(&rt));
    assert_eq!(log(&mut rt), [FULL]);
    let (x, y) = pull(&mut rt, (0.0, -80.0), 0.05);
    assert!(height(&rt) > 404.5 && height(&rt) < 428.0);
    rt.frame(0.4);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(log(&mut rt), NONE);
    let (x, y) = pull(&mut rt, (0.0, 370.0), 0.05);
    let [_, top, _, tall] = rect(&rt, "places");
    assert!(close(tall, 120.0) && close(top, 466.0), "{top} {tall}");
    assert!(shade(&rt) < 0.35);
    rt.frame(0.4);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(!rt.state.drawer.is_open());
    assert_eq!(rt.state.drawer.reason(), Reason::Swipe);
    assert!(rt.presented("places").is_none());
    assert_eq!(focused(&rt), "places-trigger");
    click(&mut rt, "places-trigger");
    settle(&mut rt);
    assert!(close(height(&rt), 120.0), "it starts over");
}

#[test]
fn the_app_can_refuse_and_choose() {
    let mut rt = closed(|s| s.refuse = true);
    snap(&mut rt, HALF);
    click(&mut rt, "places-trigger");
    settle(&mut rt);
    assert!(close(height(&rt), 250.0), "named before it opened");
    move_by(&mut rt, (0.0, -150.0));
    assert_eq!(log(&mut rt), [FULL]);
    assert!(close(height(&rt), 250.0));
    snap(&mut rt, PEEK);
    assert!(close(height(&rt), 120.0));
    assert_eq!(log(&mut rt), NONE);
}

#[test]
fn the_handle_resizes_it_from_the_keyboard() {
    let mut rt = opened(|_| {});
    assert_eq!(focused(&rt), "places-handle");
    let handle = node(&rt, "places-handle");
    assert_eq!(handle.role(), Role::Slider);
    assert_eq!(handle.label(), Some("Places"));
    assert_eq!(handle.value(), Some("24%"));
    press(&mut rt, Key::Up);
    settle(&mut rt);
    assert!(close(height(&rt), 250.0));
    assert_eq!(node(&rt, "places-handle").value(), Some("50%"));
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Up);
    assert_eq!(log(&mut rt), [HALF, FULL]);
    for key in [Key::Home, Key::End, Key::Down, Key::Left] {
        press(&mut rt, key);
    }
    assert_eq!(log(&mut rt), [PEEK, FULL, HALF]);
    press(&mut rt, Key::Enter);
    press(&mut rt, space());
    assert_eq!(log(&mut rt), [FULL, PEEK], "a press goes around");
    assert_eq!(focused(&rt), "places-handle");
    settle(&mut rt);
    click(&mut rt, "places-handle");
    assert_eq!(log(&mut rt), [HALF]);
}

#[test]
fn escape_puts_a_drag_back_and_then_closes() {
    let mut rt = opened(|_| {});
    let (x, y) = pull(&mut rt, (0.0, -140.0), 0.05);
    press(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(rt.state.drawer.is_open());
    assert!(close(height(&rt), 120.0));
    rt.pointer_move(x, y - 10.0);
    rt.pointer_up(x, y - 10.0);
    settle(&mut rt);
    assert!(close(height(&rt), 120.0));
    press(&mut rt, Key::Escape);
    settle(&mut rt);
    assert!(!rt.state.drawer.is_open());
    assert_eq!(focused(&rt), "places-trigger");
    assert_eq!(log(&mut rt), NONE);
}

#[test]
fn the_page_stays_usable_at_low_stops() {
    let mut rt = opened(|s| s.clear = Some(HALF));
    assert!(rt.state.drawer.is_page_usable());
    assert!(!node(&rt, "places").is_modal());
    assert!(shade(&rt) < 0.01);
    click(&mut rt, "pin");
    assert_eq!(rt.state.pins, 1);
    assert!(rt.state.drawer.is_open());
    rt.update(|_, tx| tx.focus("pin", true));
    rt.frame(0.0);
    assert_eq!(focused(&rt), "pin");
    snap(&mut rt, FULL);
    assert_eq!(focused(&rt), "places-handle", "focus moves in");
    assert!(node(&rt, "places").is_modal());
    assert!(shade(&rt) > 0.99);
    for _ in 0..4 {
        press(&mut rt, Key::Tab);
        assert_ne!(focused(&rt), "pin");
    }
    snap(&mut rt, HALF);
    let reached = (0..4).any(|_| {
        press(&mut rt, Key::Tab);
        focused(&rt) == "pin"
    });
    assert!(reached, "Tab leaves the drawer");
    assert!(rt.state.drawer.is_open());
    rt.update(|s, tx| {
        tx.focus("pin", true);
        s.drawer.close(Reason::Imperative, tx);
    });
    settle(&mut rt);
    assert_eq!(focused(&rt), "pin", "focus stays on the page");
    rt.update(|s, tx| s.drawer.open(tx));
    settle(&mut rt);
    snap(&mut rt, FULL);
    let (x, y) = center(&rt, "pin");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.pins, 1);
    assert!(!rt.state.drawer.is_open(), "a press on the backdrop closes");
}

struct Finger {
    at: (f32, f32),
    time: f64,
}

impl Finger {
    fn down(rt: &mut Runtime<App>, at: (f32, f32)) -> Self {
        let time = rt.clock();
        rt.touch(1, TouchPhase::Started, at.0, at.1, time);
        rt.frame(0.016);
        Self { at, time }
    }

    fn to(&mut self, rt: &mut Runtime<App>, (dx, dy): (f32, f32)) {
        for _ in 0..4 {
            self.at.0 += dx / 4.0;
            self.at.1 += dy / 4.0;
            self.time += 0.03;
            rt.touch(1, TouchPhase::Moved, self.at.0, self.at.1, self.time);
            rt.frame(0.03);
        }
    }

    fn up(mut self, rt: &mut Runtime<App>, phase: TouchPhase) {
        self.time += 0.4;
        rt.frame(0.4);
        rt.touch(1, TouchPhase::Moved, self.at.0, self.at.1, self.time);
        rt.touch(1, phase, self.at.0, self.at.1, self.time);
        for _ in 0..60 {
            rt.frame(0.03);
        }
    }
}

#[test]
fn a_touch_scrolls_the_content_first() {
    let mut rt = opened(|_| {});
    snap(&mut rt, HALF);
    let at = center(&rt, "places-body");
    let top = rect(&rt, "row-0")[1];
    let mut finger = Finger::down(&mut rt, at);
    finger.to(&mut rt, (0.0, -60.0));
    assert!(close(height(&rt), 250.0));
    assert!(rect(&rt, "row-0")[1] < top - 40.0, "it scrolled");
    finger.to(&mut rt, (0.0, 50.0));
    assert!(close(height(&rt), 250.0), "{}", height(&rt));
    // Past the start of the content, the same finger moves the drawer.
    finger.to(&mut rt, (0.0, 40.0));
    finger.to(&mut rt, (0.0, 80.0));
    let held = height(&rt);
    assert!(held > 130.0 && held < 180.0, "{held}");
    finger.up(&mut rt, TouchPhase::Ended);
    assert_eq!(log(&mut rt), [PEEK]);
    assert!(close(height(&rt), 120.0));
    let [_, body, _, _] = rect(&rt, "places-body");
    assert!(rect(&rt, "row-0")[1] - body < 8.0, "nothing scrolled on");
}

#[test]
fn content_that_fits_moves_it_both_ways() {
    for side in [Side::Bottom, Side::Right] {
        let mut rt = opened(|s| (s.rows, s.side) = (1, side));
        snap(&mut rt, HALF);
        let length = |rt: &Runtime<App>| match side {
            Side::Top | Side::Bottom => height(rt),
            Side::Left | Side::Right => rect(rt, "places")[2],
        };
        let before = length(&rt);
        let at = center(&rt, "places-body");
        let mut finger = Finger::down(&mut rt, at);
        let by = match side {
            Side::Top | Side::Bottom => (0.0, -100.0),
            Side::Left | Side::Right => (-100.0, 0.0),
        };
        finger.to(&mut rt, by);
        let grown = length(&rt);
        assert!(grown > before + 40.0, "{side:?} {before} {grown}");
        finger.up(&mut rt, TouchPhase::Cancelled);
        assert!(close(length(&rt), before), "{side:?}");
        assert_eq!(log(&mut rt), NONE);
    }
}

#[test]
fn a_mouse_in_the_content_does_not_drag_it() {
    let mut rt = opened(|_| {});
    snap(&mut rt, HALF);
    let (x, y) = center(&rt, "places-body");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 90.0);
    rt.frame(0.1);
    assert!(close(height(&rt), 250.0));
    rt.pointer_up(x, y + 90.0);
    settle(&mut rt);
    assert!(close(height(&rt), 250.0));
}

#[test]
fn a_resize_keeps_the_stop_and_a_lost_one_moves_to_the_nearest() {
    let mut rt = opened(|s| s.style = theme(false));
    snap(&mut rt, HALF);
    for _ in 0..60 {
        rt.frame(0.03);
    }
    rt.set_viewport((600.0, 800.0), 1.0);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(close(height(&rt), 400.0), "{}", height(&rt));
    assert_eq!(log(&mut rt), NONE);
    rt.update(|s, _| s.points = vec![PEEK, SnapPoint::Points(450.0)]);
    for _ in 0..60 {
        rt.frame(0.03);
    }
    assert!(close(height(&rt), 450.0), "{}", height(&rt));
    assert_eq!(log(&mut rt), [SnapPoint::Points(450.0)]);
    let (x, y) = pull(&mut rt, (0.0, 20.0), 0.05);
    rt.update(|s, _| s.points = vec![PEEK]);
    rt.frame(0.4);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    for _ in 0..60 {
        rt.frame(0.03);
    }
    assert!(close(height(&rt), 120.0), "{}", height(&rt));
    assert!(rt.state.drawer.is_open());
}

#[test]
fn it_moves_on_springs_and_can_be_caught() {
    let mut rt = opened(|s| s.style = theme(false));
    for _ in 0..60 {
        rt.frame(0.03);
    }
    assert!(close(height(&rt), 120.0));
    press(&mut rt, Key::End);
    for _ in 0..6 {
        rt.frame(0.016);
    }
    let moving = height(&rt);
    assert!(moving > 125.0 && moving < 400.0, "{moving}");
    let (x, y) = center(&rt, "places-handle");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_move(x, y - 10.0);
    rt.frame(0.0);
    let held = height(&rt);
    assert!((held - moving - 10.0).abs() < 12.0, "{moving} {held}");
    rt.pointer_up(x, y - 10.0);
    for _ in 0..60 {
        rt.frame(0.03);
    }
    let rest = height(&rt);
    assert!(
        [120.0, 250.0, 404.0].iter().any(|s| close(rest, *s)),
        "{rest}"
    );
}

#[test]
fn a_drawer_that_must_stay_settles_on_its_smallest_stop() {
    let mut rt = opened(|s| s.drawer.set_dismissible(false));
    snap(&mut rt, HALF);
    let (x, y) = pull(&mut rt, (0.0, 240.0), 0.05);
    assert!(rect(&rt, "places")[1] < 410.0);
    rt.frame(0.4);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.state.drawer.is_open());
    assert!(close(height(&rt), 120.0));
    assert_eq!(log(&mut rt), [PEEK]);
}

#[test]
fn the_actions_stay_at_the_bottom_below_short_content() {
    for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
        let mut rt = opened(|s| {
            s.side = side;
            s.rows = 2;
        });
        snap(&mut rt, FULL);
        let [_, top, _, height] = rect(&rt, "places");
        let [_, close_top, _, close_height] = rect(&rt, "places-close");
        let below = top + height - close_top - close_height;
        assert!((0.0..60.0).contains(&below), "{side:?} {below}");
        let [_, row, _, row_height] = rect(&rt, "row-1");
        assert!(close_top > row + row_height + 50.0, "{side:?}");
    }
}
