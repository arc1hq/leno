use crate::support::{center, click_at, close, fill, focused, node, press, rect};
use leno_rune_ui::{
    Theme, WheelGroup, WheelPicker, theme,
    theme::Density,
    wheel_picker::{Event, Model},
};
use rune::{
    Cx, El, Env, Key, Runtime, TouchPhase, Tx, WheelEvent, col,
    rune_a11y::{Action, Role},
};

const WIDTH: f32 = 200.0;
const ROW: f32 = 28.0;
const NONE: [usize; 0] = [];

struct App {
    style: Theme,
    hour: Model,
    minute: Model,
    half: Model,
    rows: u16,
    rtl: bool,
    alone: bool,
    refuse: Option<usize>,
    hours: Vec<usize>,
}

fn hour(s: &mut App, event: Event, tx: &mut Tx) {
    let before = s.hour.selected().unwrap_or_default();
    if s.hour.on(event, tx) {
        let to = s.hour.selected().unwrap_or_default();
        s.hours.push(to);
        if s.refuse == Some(to) {
            s.hour.set_selected(before, tx);
        }
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let wheel = |name| WheelPicker::new(s.style, name).rows(s.rows);
    let picker = if s.alone {
        wheel("Hour").build(&s.hour, hour)
    } else {
        WheelGroup::new(s.style, "Alarm")
            .rtl(s.rtl)
            .wheel(wheel("Hour"), &s.hour, hour)
            .wheel(wheel("Minute"), &s.minute, |s: &mut App, event, tx| {
                s.minute.on(event, tx);
            })
            .wheel(wheel("Half"), &s.half, |s: &mut App, event, tx| {
                s.half.on(event, tx);
            })
            .build::<App>("alarm")
    };
    col()
        .w_full()
        .h_full()
        .padding(40.0)
        .items_start()
        .child(col().w(WIDTH).child(picker))
}

fn start(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let hours = (1..=12).map(|hour| format!("{hour:02}"));
    let minutes = (0..60).map(|minute| format!("{minute:02}"));
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        hour: Model::new("hour", hours, 6),
        minute: Model::new("minute", minutes, 30).looping(true),
        half: Model::new("half", ["AM", "PM"], 0),
        rows: 5,
        rtl: false,
        alone: false,
        refuse: None,
        hours: Vec::new(),
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (400.0, 300.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn moving(app: &mut App) {
    app.style = theme(false);
}

fn at(rt: &Runtime<App>) -> usize {
    rt.state.hour.selected().unwrap_or(usize::MAX)
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..40 {
        rt.frame(0.05);
    }
}

/// Press, move in steps and let go without speed.
fn drag(rt: &mut Runtime<App>, key: &str, by: f32) {
    let (x, y) = center(rt, key);
    pull(rt, (x, y), by);
    rt.frame(0.2);
    rt.pointer_up(x, y + by);
    rt.frame(0.0);
}

fn pull(rt: &mut Runtime<App>, (x, y): (f32, f32), by: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.01);
    for step in 1_u8..=5 {
        rt.pointer_move(x, y + by * f32::from(step) / 5.0);
        rt.frame(0.01);
    }
}

fn middle(rt: &Runtime<App>, wheel: &str) -> f32 {
    center(rt, wheel).1
}

/// Whether the option is drawn at the center of its wheel.
fn centered(rt: &Runtime<App>, wheel: &str, index: usize) -> bool {
    let (_, y) = center(rt, &format!("{wheel}-option-{index}"));
    close(y, middle(rt, wheel))
}

#[test]
fn the_selected_option_is_drawn_at_the_center() {
    let rt = start(|_| {});
    let [x, y, w, h] = rect(&rt, "alarm");
    assert_eq!((w, h), (WIDTH, ROW * 5.0));
    assert!(centered(&rt, "hour", 6) && centered(&rt, "minute", 30));
    assert!(centered(&rt, "half", 0));
    let [left, _, wide, _] = rect(&rt, "hour");
    assert!(close(left, x) && wide < w / 3.0);
    let next = rect(&rt, "hour-option-7");
    assert!(close(next[3], ROW) && close(next[1], y + ROW * 3.0));
}

#[test]
fn a_wheel_works_alone_and_follows_the_density() {
    let rt = start(|s| {
        s.alone = true;
        s.rows = 2;
        s.style = s.style.with_density(Density::Compact);
    });
    assert_eq!(rect(&rt, "hour")[2..], [WIDTH, 24.0 * 3.0]);
    assert!(centered(&rt, "hour", 6));
    assert!(rt.presented("alarm").is_none());
    assert!(fill(&rt, "hour").is_none());
}

#[test]
fn a_drag_turns_the_wheel_and_commits_once() {
    let mut rt = start(|_| {});
    let (x, y) = center(&rt, "hour");
    pull(&mut rt, (x, y), -ROW * 2.0);
    assert!(rt.state.hour.is_dragging());
    assert_eq!(at(&rt), 8);
    assert!(centered(&rt, "hour", 8), "it stays under the pointer");
    assert_eq!(rt.state.hours, NONE);
    rt.frame(0.2);
    rt.pointer_up(x, y - ROW * 2.0);
    rt.frame(0.0);
    assert_eq!(rt.state.hours, [8]);
    assert_eq!(focused(&rt), "hour");
    drag(&mut rt, "hour", -400.0);
    assert_eq!(at(&rt), 11, "it stops at the last option");
    assert!(centered(&rt, "hour", 11));
}

#[test]
fn a_flick_goes_on_and_a_press_catches_it() {
    let mut rt = start(|s| {
        moving(s);
        s.hour = Model::new("hour", (0..60).map(|n| n.to_string()), 0);
    });
    let (x, y) = center(&rt, "hour");
    pull(&mut rt, (x, y), -ROW * 2.0);
    rt.pointer_up(x, y - ROW * 2.0);
    rt.frame(0.0);
    let landing = at(&rt);
    assert!(landing > 4, "{landing}");
    assert_eq!(rt.state.hours, [landing]);
    assert!(!centered(&rt, "hour", landing));
    rt.frame(0.1);
    rt.pointer_down(x, y);
    rt.frame(0.3);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    let caught = at(&rt);
    assert!(caught > 1 && caught < landing, "{caught} {landing}");
    settle(&mut rt);
    assert!(centered(&rt, "hour", caught));
    assert_eq!(rt.state.hours, [landing, caught]);
}

#[test]
fn a_click_picks_a_visible_row() {
    let mut rt = start(|s| s.hour.set_selected(6, &Tx::default()));
    let (x, y) = center(&rt, "hour");
    click_at(&mut rt, (x, y + ROW * 2.0));
    assert_eq!(at(&rt), 8);
    click_at(&mut rt, (x, y));
    assert_eq!(rt.state.hours, [8], "the center is chosen already");
}

#[test]
fn keys_turn_it_and_typing_finds_an_option() {
    let mut rt = start(|_| {});
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "hour");
    for (key, to) in [
        (Key::Down, 7),
        (Key::Up, 6),
        (Key::PageDown, 10),
        (Key::PageUp, 6),
        (Key::End, 11),
        (Key::Home, 0),
        (Key::Text("9".into()), 8),
    ] {
        press(&mut rt, key);
        assert_eq!(at(&rt), to);
    }
    assert!(centered(&rt, "hour", 8));
    rt.frame(2.0);
    press(&mut rt, Key::Text("1".into()));
    press(&mut rt, Key::Text("2".into()));
    assert_eq!(at(&rt), 11);
    press(&mut rt, Key::Text("x".into()));
    assert_eq!(at(&rt), 11);
}

#[test]
fn arrows_move_between_wheels() {
    for rtl in [false, true] {
        let mut rt = start(|s| {
            s.rtl = rtl;
            s.minute = Model::new("minute", ["00"], 0);
        });
        let (next, back) = if rtl {
            (Key::Left, Key::Right)
        } else {
            (Key::Right, Key::Left)
        };
        assert_eq!(rect(&rt, "hour")[0] > rect(&rt, "half")[0], rtl);
        press(&mut rt, Key::Tab);
        press(&mut rt, back.clone());
        assert_eq!(focused(&rt), "hour", "{rtl}");
        press(&mut rt, next.clone());
        press(&mut rt, next.clone());
        press(&mut rt, next);
        assert_eq!(focused(&rt), "half");
        press(&mut rt, back);
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt), "half");
    }
}

#[test]
fn a_looping_wheel_goes_around_both_ways() {
    let mut rt = start(moving);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::End);
    for (key, to) in [
        (Key::Down, 0),
        (Key::Down, 1),
        (Key::Up, 0),
        (Key::Up, 59),
        (Key::Up, 58),
    ] {
        press(&mut rt, key);
        assert_eq!(rt.state.minute.selected(), Some(to));
        settle(&mut rt);
        assert!(centered(&rt, "minute", to));
    }
    press(&mut rt, Key::Home);
    settle(&mut rt);
    assert!(centered(&rt, "minute", 0));
    let above = center(&rt, "minute-option-59").1;
    assert!(close(above, middle(&rt, "minute") - ROW));
    drag(&mut rt, "minute", ROW * 3.0);
    settle(&mut rt);
    assert_eq!(rt.state.minute.selected(), Some(57));
    assert!(centered(&rt, "minute", 57));
}

#[test]
fn a_mouse_wheel_steps_and_a_trackpad_scrolls() {
    let mut rt = start(|_| {});
    let (x, y) = center(&rt, "hour");
    let scroll = |rt: &mut Runtime<App>, dy: f32, ticks: Option<f32>| {
        let mut event = WheelEvent::default();
        (event.x, event.y, event.dy) = (x, y, dy);
        (event.precise, event.ticks) = (ticks.is_none(), ticks);
        rt.wheel_event(event);
        rt.frame(0.0);
    };
    scroll(&mut rt, -60.0, Some(-1.0));
    assert_eq!(at(&rt), 7);
    scroll(&mut rt, -ROW * 0.6, None);
    assert_eq!(at(&rt), 7);
    scroll(&mut rt, -ROW * 0.6, None);
    assert_eq!(at(&rt), 8);
    scroll(&mut rt, ROW * 2.0, None);
    assert_eq!(at(&rt), 6);
}

#[test]
fn a_finger_turns_it_at_once() {
    let mut rt = start(|_| {});
    let (x, y) = center(&rt, "hour");
    let mut time = rt.clock();
    rt.touch(1, TouchPhase::Started, x, y, time);
    for step in 1_u8..=6 {
        time += 0.05;
        rt.touch(1, TouchPhase::Moved, x, y + 5.0 * f32::from(step), time);
        rt.frame(0.05);
    }
    time += 0.3;
    rt.frame(0.3);
    rt.touch(1, TouchPhase::Ended, x, y + 30.0, time);
    rt.frame(0.0);
    assert_eq!(at(&rt), 5);
}

#[test]
fn escape_puts_a_drag_back() {
    let mut rt = start(|_| {});
    let (x, y) = center(&rt, "hour");
    pull(&mut rt, (x, y), -ROW * 3.0);
    assert_eq!(at(&rt), 9);
    press(&mut rt, Key::Escape);
    assert_eq!(at(&rt), 6);
    rt.pointer_move(x, y - ROW * 4.0);
    rt.pointer_up(x, y - ROW * 4.0);
    rt.frame(0.0);
    assert_eq!(at(&rt), 6);
    assert!(centered(&rt, "hour", 6));
    assert_eq!(rt.state.hours, NONE);
}

#[test]
fn disabled_options_are_skipped_and_a_disabled_wheel_stays() {
    let mut rt = start(|s| s.half.set_disabled(true, &mut Tx::default()));
    rt.update(|s, tx| s.hour.set_disabled_options([7, 8], tx));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    assert_eq!(at(&rt), 9);
    drag(&mut rt, "hour", ROW);
    assert_ne!(at(&rt), 8);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Right);
    assert_eq!(focused(&rt), "minute");
    drag(&mut rt, "half", -ROW);
    assert_eq!(rt.state.half.selected(), Some(0));
    assert!(node(&rt, "half").is_disabled());
}

#[test]
fn the_app_can_refuse_an_option() {
    let mut rt = start(|s| s.refuse = Some(7));
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    assert_eq!((at(&rt), rt.state.hours.len()), (6, 1));
    assert!(centered(&rt, "hour", 6));
}

#[test]
fn options_can_go_away_during_a_drag() {
    let mut rt = start(|_| {});
    let (x, y) = center(&rt, "hour");
    pull(&mut rt, (x, y), -ROW * 4.0);
    rt.update(|s, tx| {
        assert_eq!(s.hour.set_labels(["01", "02", "03"], tx), Some(2));
    });
    rt.frame(0.2);
    rt.pointer_up(x, y - ROW * 4.0);
    rt.frame(0.0);
    assert_eq!(at(&rt), 2);
    assert!(centered(&rt, "hour", 2));
    assert_eq!(focused(&rt), "hour");
    rt.update(|s, tx| {
        s.hour.set_labels([""; 0], tx);
    });
    rt.frame(0.0);
    assert_eq!(rt.state.hour.selected(), None);
    press(&mut rt, Key::Down);
}

#[test]
fn each_wheel_is_announced_with_its_name_and_value() {
    let mut rt = start(|_| {});
    let group = node(&rt, "alarm");
    assert_eq!((group.role(), group.label()), (Role::Group, Some("Alarm")));
    let wheel = node(&rt, "hour");
    assert_eq!(wheel.role(), Role::SpinButton);
    assert_eq!((wheel.label(), wheel.value()), (Some("Hour"), Some("07")));
    assert_eq!(wheel.numeric_value(), Some(7.0));
    assert_eq!(wheel.max_numeric_value(), Some(12.0));
    assert!(wheel.supports_action(Action::Increment));
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    assert_eq!(node(&rt, "hour").value(), Some("08"));
    let text = rt.accessibility_tree().nodes.into_iter();
    assert_eq!(text.filter(|(_, n)| n.label() == Some("08")).count(), 0);
}

#[test]
fn a_wheel_without_options_takes_no_focus() {
    let mut rt = start(|app| {
        app.minute = Model::new("minute", [""; 0], 0);
    });
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    assert_eq!(focused(&rt), "half");
}

fn scroll(rt: &mut Runtime<App>, dx: f32, dy: f32) {
    let (x, y) = center(rt, "hour");
    let mut event = WheelEvent::default();
    (event.x, event.y, event.dx, event.dy) = (x, y, dx, dy);
    event.precise = true;
    rt.wheel_event(event);
    rt.frame(0.0);
}

#[test]
fn the_app_can_refuse_an_option_that_a_trackpad_scrolls_to() {
    let mut rt = start(|s| s.refuse = Some(7));
    scroll(&mut rt, 0.0, -ROW);
    for _ in 0..4 {
        rt.frame(1.0);
    }
    assert_eq!(at(&rt), 6);
    assert!(centered(&rt, "hour", 6));
}

#[test]
fn a_scroll_across_the_wheel_leaves_it_alone() {
    let mut rt = start(|_| {});
    scroll(&mut rt, -60.0, -ROW);
    assert_eq!(at(&rt), 6);
}
