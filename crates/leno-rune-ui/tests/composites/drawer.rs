use crate::support::{center, click, close, focused, node, point, press, rect};
use leno_rune::Reason;
use leno_rune::overlay;
use leno_rune_ui::{
    ButtonKind, Controls, Drawer, Theme,
    drawer::{Model, Side, model},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Runtime, col, el, rune_a11y::Role};

struct App {
    style: Theme,
    drawer: Model,
    side: Side,
    rtl: bool,
    disabled: bool,
    rows: usize,
    applied: usize,
}

fn drawer(s: &mut App) -> &mut Model {
    &mut s.drawer
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let rows = (0..s.rows).map(|i| el().key(format!("row-{i}")).w_full().h(30.0));
    let filters = Drawer::new(
        s.style,
        "Filters",
        "File types",
        "Choose what to show.",
        "Done",
    )
    .side(s.side)
    .disabled(s.disabled)
    .content(
        col()
            .w_full()
            .child(ui.button("inside", "Inside", ButtonKind::Outline, |_: &mut App, _| {}))
            .children(rows),
    )
    .action(
        ui.button("apply", "Apply", ButtonKind::Outline, |s: &mut App, tx| {
            s.applied += 1;
            s.drawer.close(Reason::ClosePress, tx);
        }),
    )
    .build(&s.drawer, drawer);
    let page = col()
        .w_full()
        .h_full()
        .center()
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(filters)
        .child(ui.button("other", "Other", ButtonKind::Outline, |_: &mut App, _| {}));
    overlay::root(page)
}

fn sized(size: (f32, f32), setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        drawer: model("drawer"),
        side: Side::Bottom,
        rtl: false,
        disabled: false,
        rows: 3,
        applied: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, size, Env::default());
    rt.frame(0.0);
    rt
}

fn opened(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut rt = sized((800.0, 600.0), setup);
    click(&mut rt, "drawer-trigger");
    rt.frame(0.0);
    assert!(rt.state.drawer.is_open());
    rt
}

/// Press at the heading, move by `(dx, dy)` in steps, and stay there.
fn pull(rt: &mut Runtime<App>, key: &str, (dx, dy): (f32, f32), step: f64) -> (f32, f32) {
    let (x, y) = center(rt, key);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for i in 1_u8..=10 {
        let part = f32::from(i) / 10.0;
        rt.pointer_move(x + dx * part, y + dy * part);
        rt.frame(step);
    }
    (x + dx, y + dy)
}

fn shade(rt: &Runtime<App>) -> f32 {
    rt.presented("drawer-backdrop").map_or(0.0, |(_, o)| o)
}

#[test]
fn it_sits_on_the_window_edge_and_names_itself() {
    let width = theme(false).metrics.drawer.width;
    let rt = opened(|_| {});
    let [x, y, w, h] = rect(&rt, "drawer");
    assert!(
        close(x, 0.0) && close(w, 800.0) && close(y + h, 600.0),
        "{y} {h}"
    );
    let panel = node(&rt, "drawer");
    assert_eq!((panel.role(), panel.is_modal()), (Role::Dialog, true));
    assert_eq!(panel.label(), Some("File types"));
    assert_eq!(panel.description(), Some("Choose what to show."));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    for (side, left) in [(Side::Left, 0.0), (Side::Right, 800.0 - width)] {
        for rtl in [false, true] {
            let rt = opened(|s| (s.side, s.rtl) = (side, rtl));
            let [x, y, w, h] = rect(&rt, "drawer");
            assert!(close(x, left) && close(w, width), "{side:?} {rtl} {x} {w}");
            assert!(close(y, 0.0) && close(h, 600.0));
            assert!(rt.presented("drawer-handle").is_none());
        }
    }
    let rt = opened(|s| s.side = Side::Top);
    assert!(close(rect(&rt, "drawer")[1], 0.0));
    let [_, y, _, h] = rect(&rt, "drawer-handle");
    let [_, top, _, tall] = rect(&rt, "drawer");
    assert!(close(y + h, top + tall), "the handle is on the inner edge");
}

#[test]
fn a_short_window_keeps_room_and_scrolls_the_content() {
    let mut rt = opened(|s| s.rows = 60);
    let room = theme(false).metrics.drawer.room;
    assert!(close(rect(&rt, "drawer")[1], room));
    let body = rect(&rt, "drawer-body");
    assert!(body[1] + body[3] < 600.0);
    assert!(rect(&rt, "row-59")[1] > 600.0);
    let [_, y, _, h] = rect(&rt, "drawer-close");
    assert!(y > body[1] + body[3] - 0.5 && y + h <= 600.0);
    rt.set_viewport((280.0, 300.0), 1.0);
    rt.frame(0.0);
    let panel = rect(&rt, "drawer");
    assert!(close(panel[1], room) && close(panel[2], 280.0), "{panel:?}");
    let [_, y, _, h] = rect(&rt, "drawer-close");
    assert!(y + h <= 300.0);
    let rt = sized((300.0, 400.0), |s| s.side = Side::Right);
    let mut rt = rt;
    click(&mut rt, "drawer-trigger");
    rt.frame(0.0);
    assert!(close(rect(&rt, "drawer")[2], 225.0), "at most its share");
}

#[test]
fn focus_is_trapped_and_returns_to_the_trigger() {
    let mut rt = sized((800.0, 600.0), |_| {});
    rt.update(|_, tx| tx.focus("drawer-trigger", true));
    rt.frame(0.0);
    press(&mut rt, Key::Enter);
    rt.frame(0.0);
    assert_eq!(focused(&rt), "drawer-close");
    for next in ["apply", "inside", "drawer-close"] {
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt), next);
    }
    press(&mut rt, Key::Escape);
    rt.frame(0.0);
    assert!(!rt.state.drawer.is_open());
    assert_eq!(rt.state.drawer.reason(), Reason::EscapeKey);
    assert_eq!(focused(&rt), "drawer-trigger");
}

#[test]
fn the_scrim_and_buttons_close_it() {
    let mut rt = opened(|_| {});
    point(&mut rt, (400.0, 40.0));
    rt.pointer_down(400.0, 40.0);
    rt.pointer_up(400.0, 40.0);
    rt.frame(0.0);
    assert_eq!(rt.state.drawer.reason(), Reason::OutsidePress);
    assert!(!rt.state.drawer.is_open());
    click(&mut rt, "drawer-trigger");
    rt.frame(0.0);
    click(&mut rt, "drawer-close");
    assert!(!rt.state.drawer.is_open());
    click(&mut rt, "drawer-trigger");
    rt.frame(0.0);
    click(&mut rt, "apply");
    assert!(!rt.state.drawer.is_open());
    assert_eq!(rt.state.applied, 1);
}

#[test]
fn a_disabled_trigger_opens_nothing() {
    let mut rt = sized((800.0, 600.0), |s| s.disabled = true);
    click(&mut rt, "drawer-trigger");
    assert!(!rt.state.drawer.is_open());
    assert!(node(&rt, "drawer-trigger").is_disabled());
}

#[test]
fn a_drag_follows_and_a_short_one_springs_back() {
    let mut rt = opened(|_| {});
    let before = rect(&rt, "drawer");
    let end = pull(&mut rt, "drawer-title", (3.0, 60.0), 0.1);
    assert!(rt.state.drawer.dragging());
    let held = rect(&rt, "drawer");
    assert!(close(held[1], before[1] + 60.0) && close(held[0], before[0]));
    let share = 60.0 / before[3];
    assert!((shade(&rt) - (1.0 - share)).abs() < 0.02, "{}", shade(&rt));
    rt.pointer_up(end.0, end.1);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(rt.state.drawer.is_open() && !rt.state.drawer.dragging());
    assert!(close(rect(&rt, "drawer")[1], before[1]));
    assert!(shade(&rt) > 0.99);
}

#[test]
fn a_long_drag_or_a_flick_closes_it() {
    for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
        for (reach, step) in [(0.7, 0.1), (0.2, 0.004)] {
            let mut rt = opened(|s| s.side = side);
            let [_, _, w, h] = rect(&rt, "drawer");
            let by = match side {
                Side::Bottom => (0.0, h * reach),
                Side::Top => (0.0, -h * reach),
                Side::Left => (-w * reach, 0.0),
                Side::Right => (w * reach, 0.0),
            };
            let end = pull(&mut rt, "drawer-title", by, step);
            rt.pointer_up(end.0, end.1);
            rt.frame(0.0);
            assert!(!rt.state.drawer.is_open(), "{side:?} {reach}");
            assert_eq!(rt.state.drawer.reason(), Reason::Swipe);
            rt.frame(0.0);
            assert_eq!(focused(&rt), "drawer-trigger");
            click(&mut rt, "drawer-trigger");
            rt.frame(0.0);
            let [x, y, w, h] = rect(&rt, "drawer");
            assert!(
                x > -0.5 && y > -0.5 && x + w < 800.5 && y + h < 600.5,
                "back at rest"
            );
            assert!(shade(&rt) > 0.99);
        }
    }
}

#[test]
fn a_drag_the_other_way_resists_and_escape_lets_go() {
    let mut rt = opened(|_| {});
    let before = rect(&rt, "drawer")[1];
    let end = pull(&mut rt, "drawer-handle", (0.0, -100.0), 0.05);
    let held = rect(&rt, "drawer")[1];
    assert!(held < before && held > before - 20.0, "{held} {before}");
    assert!(shade(&rt) > 0.99);
    rt.pointer_up(end.0, end.1);
    rt.frame(0.0);
    assert!(rt.state.drawer.is_open());
    let end = pull(&mut rt, "drawer-handle", (0.0, 150.0), 0.05);
    press(&mut rt, Key::Escape);
    rt.frame(0.0);
    assert!(rt.state.drawer.is_open(), "Escape ends the drag first");
    assert!(close(rect(&rt, "drawer")[1], before));
    rt.pointer_up(end.0, end.1);
    rt.frame(0.0);
    assert!(rt.state.drawer.is_open());
}

#[test]
fn a_drawer_that_must_stay_springs_back() {
    let mut rt = opened(|s| s.drawer.set_dismissible(false));
    let before = rect(&rt, "drawer")[1];
    let end = pull(&mut rt, "drawer-title", (0.0, 300.0), 0.05);
    rt.pointer_up(end.0, end.1);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(rt.state.drawer.is_open());
    assert!(close(rect(&rt, "drawer")[1], before));
}

#[test]
fn it_slides_with_motion_and_jumps_without() {
    let mut rt = sized((800.0, 600.0), |s| s.style = theme(false));
    let at = center(&rt, "drawer-trigger");
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.frame(0.016);
    rt.frame(0.016);
    let [_, y, _, h] = rect(&rt, "drawer");
    let rest = 600.0 - h;
    assert!(y > rest + h * 0.5, "{y} {rest}");
    assert!(shade(&rt) < 0.6);
    for _ in 0..80 {
        rt.frame(0.016);
    }
    assert!(close(rect(&rt, "drawer")[1], rest));
    rt.frame(0.5);
    assert!(!rt.animating());
    let end = pull(&mut rt, "drawer-title", (0.0, h * 0.6), 0.05);
    let left = rect(&rt, "drawer")[1];
    rt.pointer_up(end.0, end.1);
    rt.frame(0.016);
    rt.frame(0.016);
    let leaving = rect(&rt, "drawer")[1];
    assert!(
        leaving >= left,
        "it goes on from the hand: {leaving} {left}"
    );
    for _ in 0..80 {
        rt.frame(0.016);
    }
    assert!(rt.presented("drawer").is_none());
    let rt = opened(|_| {});
    assert!(rt.presented("drawer").is_some_and(|(_, o)| o > 0.99));
    assert!(!rt.animating());
}
