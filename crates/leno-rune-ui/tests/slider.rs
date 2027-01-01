use leno_rune_ui::{
    Slider,
    slider::{Event, Model, Steps},
    theme,
    theme::SLIDER,
};
use rune::{Cx, Direction, El, Env, Key, KeyEvent, Orientation, Runtime, Tx, col, row};

const TRACK: f32 = 212.0;
const TRAVEL: f32 = TRACK - SLIDER.thumb;

struct App {
    slider: Model,
    names: &'static [&'static str],
    page: Direction,
    commits: usize,
}

fn change(s: &mut App, event: Event, tx: &mut Tx) {
    if s.slider.on(event, tx) {
        s.commits += 1;
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let slider = Slider::new(theme(false), "Price")
        .thumbs(s.names)
        .value_text(&|value| format!("${value}"))
        .build(&s.slider, change);
    let frame = if s.slider.orientation == Orientation::Vertical {
        row().h(TRACK)
    } else {
        col().w(TRACK)
    };
    col()
        .dir(s.page)
        .w_full()
        .h_full()
        .padding(20.0)
        .items_start()
        .child(frame.child(slider))
}

fn runtime(values: &[f32], adjust: impl FnOnce(&mut Model)) -> Runtime<App> {
    let mut slider = Model::new("price", Steps::new(0.0, 100.0, 1.0), values);
    adjust(&mut slider);
    let app = App {
        slider,
        names: &["Minimum", "Maximum"],
        page: Direction::Ltr,
        commits: 0,
    };
    let mut rt = Runtime::new(app, view, (260.0, 260.0), Env::default());
    rt.frame(0.0);
    rt
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn center(rt: &Runtime<App>, at: usize) -> (f32, f32) {
    let [x, y, w, h] = rect(rt, &format!("price-thumb-{at}-face"));
    (x + w / 2.0, y + h / 2.0)
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.6, "{a} {b}");
}

#[test]
fn thumbs_stop_at_the_tracks_ends_and_the_range_joins_them() {
    let rt = runtime(&[0.0, 100.0], |_| {});
    let [x, y, width, height] = rect(&rt, "price");
    assert_eq!([width, height], [TRACK, SLIDER.thumb]);
    let low = rect(&rt, "price-thumb-0-face");
    let high = rect(&rt, "price-thumb-1-face");
    near(low[0], x);
    near(high[0] + high[2], x + width);
    near(low[1], y);
    let hit = rect(&rt, "price-thumb-0");
    near(hit[2], SLIDER.thumb + 2.0 * SLIDER.reach);
    near(hit[0], x - SLIDER.reach);
}

#[test]
fn the_pointer_and_the_thumb_agree_along_the_whole_track() {
    for target in [0.0_f32, 13.0, 50.0, 100.0] {
        let mut rt = runtime(&[40.0], |_| {});
        let [x, y, ..] = rect(&rt, "price");
        let pointer = x + SLIDER.thumb / 2.0 + TRAVEL * target / 100.0;
        rt.pointer_down(pointer, y + 6.0);
        rt.frame(0.0);
        assert_eq!(rt.state.slider.values, [target]);
        near(center(&rt, 0).0, pointer);
        rt.pointer_up(pointer, y + 6.0);
        rt.frame(0.0);
        assert_eq!(rt.state.commits, 1);
    }
}

#[test]
fn the_page_direction_does_not_mirror_the_track_again() {
    for rtl in [false, true] {
        let mut rt = runtime(&[20.0], |slider| slider.rtl = rtl);
        rt.state.page = Direction::Rtl;
        rt.frame(0.0);
        let [x, y, ..] = rect(&rt, "price");
        let share = if rtl { 0.8 } else { 0.2 };
        near(center(&rt, 0).0, x + SLIDER.thumb / 2.0 + TRAVEL * share);
        let pointer = x + SLIDER.thumb / 2.0 + TRAVEL * 0.3;
        rt.pointer_down(pointer, y + 6.0);
        rt.frame(0.0);
        assert_eq!(rt.state.slider.values, [if rtl { 70.0 } else { 30.0 }]);
        near(center(&rt, 0).0, pointer);
    }
}

#[test]
fn a_dragged_thumb_stays_under_the_pointer_from_a_grab_off_center() {
    let mut rt = runtime(&[40.0], |_| {});
    let (x, y) = center(&rt, 0);
    rt.pointer_down(x + 9.0, y - 9.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [40.0], "grabbing does not move it");
    rt.pointer_move(x + 9.0 + TRAVEL * 0.25, y);
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [65.0]);
    rt.pointer_move(x + 400.0, y);
    rt.frame(0.0);
    rt.pointer_up(x + 400.0, y);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [100.0]);
    assert_eq!(rt.state.commits, 1);
}

#[test]
fn keys_step_the_focused_thumb_and_commit_each_change() {
    let mut rt = runtime(&[20.0, 60.0], |_| {});
    let press = |rt: &mut Runtime<App>, key: Key| {
        rt.key(KeyEvent::from(key));
        rt.frame(0.0);
    };
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::PageUp);
    assert_eq!(rt.state.slider.values, [31.0, 60.0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::End);
    press(&mut rt, Key::End);
    assert_eq!(rt.state.slider.values, [31.0, 100.0]);
    assert_eq!(rt.state.commits, 3);
}

#[test]
fn vertical_and_right_to_left_sliders_run_the_other_way() {
    let mut rt = runtime(&[25.0], |s| s.orientation = Orientation::Vertical);
    let [x, y, width, height] = rect(&rt, "price");
    assert_eq!([width, height], [SLIDER.thumb, TRACK]);
    near(center(&rt, 0).1, y + height - 6.0 - TRAVEL * 0.25);
    rt.pointer_down(x + 6.0, y + 6.0);
    rt.pointer_up(x + 6.0, y + 6.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [100.0]);

    let mut rt = runtime(&[25.0], |s| s.rtl = true);
    let [x, y, width, _] = rect(&rt, "price");
    near(center(&rt, 0).0, x + width - 6.0 - TRAVEL * 0.25);
    rt.pointer_down(x + 6.0, y + 6.0);
    rt.pointer_up(x + 6.0, y + 6.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [100.0]);
}

#[test]
fn disabled_and_read_only_sliders_ignore_input() {
    for disabled in [true, false] {
        let mut rt = runtime(&[40.0], |s| {
            s.disabled = disabled;
            s.read_only = !disabled;
        });
        let (x, y) = center(&rt, 0);
        rt.pointer_down(x, y);
        rt.pointer_move(x + 60.0, y);
        rt.pointer_up(x + 60.0, y);
        rt.key(Key::Tab.into());
        rt.frame(0.0);
        rt.key(Key::Right.into());
        rt.frame(0.0);
        assert_eq!(rt.state.slider.values, [40.0]);
        assert_eq!(rt.state.commits, 0);
        let focus = (!disabled).then_some("price-thumb-0");
        assert_eq!(rt.presented_focus_key(), focus);
    }
}

#[test]
fn each_thumb_reports_its_name_value_text_and_limits() {
    let rt = runtime(&[20.0, 60.0], |_| {});
    let tree = rt.accessibility_tree();
    let node = |key: &str| {
        let found = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some(key));
        &found.unwrap().1
    };
    assert_eq!(node("price").label(), Some("Price"));
    let low = node("price-thumb-0");
    assert_eq!(format!("{:?}", low.role()), "Slider");
    assert_eq!(low.label(), Some("Minimum"));
    assert_eq!(low.value(), Some("$20"));
    assert_eq!(low.numeric_value(), Some(20.0));
    assert_eq!(low.max_numeric_value(), Some(60.0));
    assert_eq!(node("price-thumb-1").label(), Some("Maximum"));

    let mut rt = runtime(&[20.0], |_| {});
    rt.update(|s, _| s.names = &[]);
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let named = tree.nodes.iter().any(|(_, node)| {
        node.author_id() == Some("price-thumb-0") && node.label() == Some("Price")
    });
    assert!(named);
}
