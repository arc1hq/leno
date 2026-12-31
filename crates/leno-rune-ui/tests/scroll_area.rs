use leno_rune_ui::{
    ScrollArea, Theme,
    scroll_area::{Axis, Model},
    theme,
    theme::METRICS,
};
use rune::{Cx, Direction, El, Env, Key, Runtime, col, el};

const BOX: [f32; 2] = [200.0, 100.0];

struct App {
    style: Theme,
    axis: Axis,
    dir: Direction,
    content: [f32; 2],
    area: Model,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let area = ScrollArea::new(s.style).axis(s.axis).label("Cities").build(
        "list",
        &s.area,
        el().size(s.content[0], s.content[1]).key("content"),
    );
    col()
        .dir(s.dir)
        .w_full()
        .h_full()
        .padding(50.0)
        .items_start()
        .child(el().size(BOX[0], BOX[1]).child(area))
}

fn runtime(axis: Axis, content: [f32; 2], adjust: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        axis,
        dir: Direction::Ltr,
        content,
        area: Model::new(),
    };
    adjust(&mut app);
    let mut rt = Runtime::new(app, view, (300.0, 200.0), Env::default());
    settle(&mut rt);
    rt
}

fn tall() -> Runtime<App> {
    runtime(Axis::Vertical, [180.0, 400.0], |_| {})
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..40 {
        rt.frame(1.0 / 60.0);
    }
}

fn opacity(rt: &Runtime<App>, key: &str) -> f32 {
    rt.presented(key).map_or(0.0, |(_, opacity)| opacity)
}

/// The thumb inside a bar, in window coordinates.
fn thumb(rt: &Runtime<App>, bar: &str) -> [f32; 4] {
    let elements = rt.elements();
    let at = elements.iter().position(|e| e.key.as_deref() == Some(bar));
    let found = elements.iter().find(|e| at.is_some() && e.parent == at);
    assert!(found.is_some(), "{bar} has no thumb");
    found.map_or([0.0; 4], |e| e.rect)
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.8, "{a} {b}");
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(key.into());
    settle(rt);
}

#[test]
fn the_thumb_shows_the_place_and_the_share_in_view() {
    let mut rt = tall();
    let sizes = METRICS.scroll_area;
    let track = BOX[1] - 2.0 * sizes.inset;
    let [x, y, w, h] = thumb(&rt, "list-bar-y");
    near(x + w, 50.0 + BOX[0] - sizes.inset);
    near(y, 50.0 + sizes.inset);
    assert_eq!(w, sizes.thumb);
    near(h, (track * 0.25).max(sizes.least));
    rt.wheel(100.0, 100.0, -1000.0);
    settle(&mut rt);
    assert_eq!(rt.state.area.offset(), [0.0, 300.0]);
    let [_, y, _, h] = thumb(&rt, "list-bar-y");
    near(y + h, 50.0 + BOX[1] - sizes.inset);
    assert!(rt.presented("list-bar-x").is_none());
}

#[test]
fn bars_appear_with_the_pointer_or_a_scroll_and_leave_after() {
    let mut rt = tall();
    assert_eq!(opacity(&rt, "list-bar-y"), 0.0);
    rt.pointer_move(100.0, 100.0);
    settle(&mut rt);
    assert_eq!(opacity(&rt, "list-bar-y"), 1.0);
    rt.pointer_move(10.0, 10.0);
    settle(&mut rt);
    assert_eq!(opacity(&rt, "list-bar-y"), 0.0);

    rt.update(|_, tx| tx.focus("list", true));
    rt.frame(0.0);
    rt.key(Key::PageDown.into());
    for _ in 0..12 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(opacity(&rt, "list-bar-y"), 1.0);
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(opacity(&rt, "list-bar-y"), 0.0);
    assert!(!rt.animating());
}

#[test]
fn keys_scroll_a_focused_area() {
    let mut rt = tall();
    rt.key(Key::Tab.into());
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("list"));
    let y = |rt: &Runtime<App>| rt.state.area.offset()[1];
    press(&mut rt, Key::Down);
    let line = y(&rt);
    assert!(line > 0.0);
    press(&mut rt, Key::Text(" ".into()));
    let page = y(&rt);
    assert!(page > line + 40.0, "{line} {page}");
    press(&mut rt, Key::End);
    assert_eq!(y(&rt), 300.0);
    press(&mut rt, Key::PageUp);
    assert!(y(&rt) < 300.0);
    press(&mut rt, Key::Home);
    assert_eq!(y(&rt), 0.0);
}

#[test]
fn a_dragged_thumb_follows_the_pointer_out_of_the_area() {
    let mut rt = tall();
    rt.pointer_move(100.0, 100.0);
    settle(&mut rt);
    let [x, y, w, h] = thumb(&rt, "list-bar-y");
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.area.offset()[1], 0.0, "grabbing does not scroll");
    let travel = BOX[1] - 2.0 * METRICS.scroll_area.inset - h;
    rt.pointer_move(x - 90.0, y + travel / 2.0);
    settle(&mut rt);
    near(rt.state.area.offset()[1], 150.0);
    near(thumb(&rt, "list-bar-y")[1] + h / 2.0, y + travel / 2.0);
    rt.pointer_move(5.0, 199.0);
    settle(&mut rt);
    assert_eq!(rt.state.area.offset()[1], 300.0);
    assert_eq!(opacity(&rt, "list-bar-y"), 1.0, "a held bar stays");
    let held = rt
        .elements()
        .iter()
        .any(|e| e.effective_fill == Some(rt.state.style.scroll_thumb_hover));
    assert!(held);
    rt.pointer_up(5.0, 199.0);
    settle(&mut rt);
    assert_eq!(rt.state.area.offset()[1], 300.0);
    assert_eq!(opacity(&rt, "list-bar-y"), 0.0);
}

#[test]
fn a_cancelled_drag_puts_the_content_back() {
    let mut rt = tall();
    rt.pointer_move(100.0, 100.0);
    settle(&mut rt);
    let [x, y, w, h] = thumb(&rt, "list-bar-y");
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 30.0);
    settle(&mut rt);
    assert!(rt.state.area.offset()[1] > 0.0);
    rt.cancel_pointer();
    settle(&mut rt);
    assert_eq!(rt.state.area.offset()[1], 0.0);
}

#[test]
fn a_press_beside_the_thumb_moves_one_page_toward_it() {
    let mut rt = tall();
    rt.pointer_move(100.0, 100.0);
    settle(&mut rt);
    let x = 50.0 + BOX[0] - 5.0;
    let tap = |rt: &mut Runtime<App>, y: f32| {
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
        rt.state.area.offset()[1]
    };
    let first = tap(&mut rt, 145.0);
    assert!((60.0..=100.0).contains(&first), "{first}");
    let second = tap(&mut rt, 145.0);
    near(second, 2.0 * first);
    near(tap(&mut rt, 53.0), first);
}

#[test]
fn content_that_fits_has_no_bar_and_no_tab_stop() {
    let mut rt = runtime(Axis::Both, [180.0, 90.0], |_| {});
    assert!(rt.presented("list-bar-y").is_none());
    assert!(rt.presented("list-bar-x").is_none());
    rt.key(Key::Tab.into());
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), None);
    rt.update(|s, _| s.content = [180.0, 160.0]);
    settle(&mut rt);
    assert!(rt.presented("list-bar-y").is_some());
    rt.key(Key::Tab.into());
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("list"));
    rt.wheel(100.0, 100.0, -500.0);
    settle(&mut rt);
    assert_eq!(rt.state.area.offset()[1], 60.0);
    rt.update(|s, _| s.content = [180.0, 90.0]);
    settle(&mut rt);
    assert!(rt.presented("list-bar-y").is_none());
    assert_eq!(rt.state.area.offset()[1], 0.0);
}

#[test]
fn two_bars_leave_the_corner_free_and_both_drag() {
    for dir in [Direction::Ltr, Direction::Rtl] {
        let mut rt = runtime(Axis::Both, [500.0, 400.0], |s| s.dir = dir);
        let sizes = METRICS.scroll_area;
        let area = rt.presented("list-area").unwrap().0;
        rt.pointer_move(area[0] + 60.0, area[1] + 50.0);
        settle(&mut rt);
        let [x, y, w, h] = thumb(&rt, "list-bar-x");
        near(y + h, area[1] + BOX[1] - sizes.inset);
        let travel = BOX[0] - sizes.bar - 2.0 * sizes.inset - w;
        let right = area[0] + BOX[0] - sizes.inset;
        let down = thumb(&rt, "list-bar-y")[0];
        let toward = if dir == Direction::Ltr {
            near(x, area[0] + sizes.inset);
            near(down + sizes.thumb, right);
            travel
        } else {
            near(x + w, right);
            near(down, area[0] + sizes.inset);
            -travel
        };
        let (px, py) = (x + w / 2.0, y + h / 2.0);
        rt.pointer_move(px, py);
        rt.pointer_down(px, py);
        rt.pointer_move(px + toward, py);
        settle(&mut rt);
        let [across, down] = rt.state.area.offset();
        near(across, 300.0);
        near(down, 0.0);
        near(thumb(&rt, "list-bar-x")[0], x + toward);
        rt.pointer_up(px + toward, py);
        settle(&mut rt);
    }
}
