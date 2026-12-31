use super::*;
use crate::popup::Popup;
use rune::{Cx, Env, KeyEvent, Runtime, TouchPhase, col, row};

struct App {
    tip: Tooltip,
    presses: usize,
    under: usize,
    disabled: bool,
    removed: bool,
    dialog: Popup,
}

fn tip(s: &mut App) -> &mut Tooltip {
    &mut s.tip
}

fn wrapped(s: &App, key: &str, control: El) -> El {
    let trigger = s.tip.trigger(key, control, tip);
    if !s.tip.shows(key) {
        return trigger;
    }
    let bubble = el().size(120.0, 24.0).label(key);
    trigger.child(s.tip.surface(key, bubble, (Side::Top, 4.0), tip))
}

fn button(s: &App, key: &str) -> El {
    let face = el().key(key).size(60.0, 30.0).label(key);
    let face = crate::button::button(face, |s: &mut App, _| s.presses += 1);
    if s.disabled {
        face.focusable(false).disabled(true).inert()
    } else {
        face
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let under = el().key("under").absolute(40.0, 40.0).size(300.0, 50.0);
    let mut tools = row();
    if !s.removed {
        tools = tools
            .child(wrapped(s, "bold", button(s, "bold")))
            .child(wrapped(s, "italic", button(s, "italic")));
    }
    let mut root = col().size(400.0, 320.0).padding(100.0).child(
        under
            .focusable(true)
            .on_press(|s: &mut App, _: &mut Tx| s.under += 1),
    );
    root = root.child(tools);
    root = root.child(
        s.dialog
            .trigger(el().size(60.0, 30.0).label("Open"), |s: &mut App| {
                &mut s.dialog
            }),
    );
    if s.dialog.is_open() {
        let body = col()
            .size(260.0, 160.0)
            .center()
            .child(wrapped(s, "save", button(s, "save")));
        root = root.child(s.dialog.surface(body, |s: &mut App| &mut s.dialog));
    }
    crate::overlay::root(root)
}

fn runtime() -> Runtime<App> {
    let app = App {
        tip: Tooltip::new("tip"),
        presses: 0,
        under: 0,
        disabled: false,
        removed: false,
        dialog: crate::dialog::new("dialog").initial_focus("save"),
    };
    let mut rt = Runtime::new(app, view, (400.0, 320.0), Env::default());
    rt.poll = Some(|s, _, tx| s.tip.poll(tx));
    rt.frame(0.0);
    rt.window_focus(true);
    rt.frame(0.0);
    rt
}

fn hover(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

fn away(rt: &mut Runtime<App>) {
    rt.pointer_move(5.0, 300.0);
    linger(rt);
}

/// Long enough to give up on the pointer reaching the bubble.
fn linger(rt: &mut Runtime<App>) {
    for _ in 0..4 {
        rt.frame(0.02);
    }
}

fn rest(rt: &mut Runtime<App>) {
    rt.frame(0.61);
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<App>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

#[test]
fn opens_after_a_rest_then_follows_the_pointer_to_the_next_trigger() {
    let mut rt = runtime();
    hover(&mut rt, "bold");
    rt.frame(0.5);
    assert!(!rt.state.tip.is_open());
    rt.frame(0.11);
    assert_eq!(rt.state.tip.active(), Some("bold"));
    rt.frame(0.0);
    assert!(rt.find("tip").is_some());
    hover(&mut rt, "italic");
    assert_eq!(rt.state.tip.active(), Some("italic"));
    away(&mut rt);
    assert!(!rt.state.tip.is_open());
    rt.frame(0.2);
    hover(&mut rt, "bold");
    assert_eq!(rt.state.tip.active(), Some("bold"));
    away(&mut rt);
    rt.frame(0.5);
    hover(&mut rt, "bold");
    assert!(!rt.state.tip.is_open());
}

#[test]
fn a_press_closes_until_the_pointer_returns_and_still_reaches_the_control() {
    let mut rt = runtime();
    hover(&mut rt, "bold");
    rest(&mut rt);
    click(&mut rt, "bold");
    assert_eq!(rt.state.presses, 1);
    assert!(!rt.state.tip.is_open());
    assert_eq!(rt.state.tip.reason(), Reason::TriggerPress);
    let (x, y) = rt.find("bold").unwrap();
    rt.pointer_move(x + 8.0, y);
    rt.frame(0.0);
    rest(&mut rt);
    assert!(!rt.state.tip.is_open());
    away(&mut rt);
    rt.frame(0.5);
    hover(&mut rt, "bold");
    rest(&mut rt);
    assert!(rt.state.tip.is_open());
}

#[test]
fn a_press_during_the_rest_cancels_the_open() {
    let mut rt = runtime();
    hover(&mut rt, "bold");
    rt.frame(0.3);
    click(&mut rt, "bold");
    rest(&mut rt);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn keyboard_focus_opens_at_once_and_follows_focus() {
    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    assert!(!rt.state.tip.is_open());
    key(&mut rt, Key::Tab);
    assert_eq!(rt.state.tip.active(), Some("bold"));
    assert_eq!(rt.presented_focus_key(), Some("bold"));
    key(&mut rt, Key::Tab);
    assert_eq!(rt.state.tip.active(), Some("italic"));
    key(&mut rt, Key::Tab);
    assert!(!rt.state.tip.is_open());
    assert_eq!(rt.presented_focus_key(), Some("dialog-trigger"));
}

#[test]
fn keyboard_activation_closes_the_hint_and_presses_the_control() {
    for press in [Key::Enter, Key::Text(" ".into())] {
        let mut rt = runtime();
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::Tab);
        assert!(rt.state.tip.is_open());
        key(&mut rt, press);
        assert!(!rt.state.tip.is_open());
        assert_eq!(rt.state.presses, 1);
    }
}

#[test]
fn a_pointer_press_focuses_without_opening() {
    let mut rt = runtime();
    click(&mut rt, "bold");
    rest(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("bold"));
    assert!(!rt.state.tip.is_open());
}

#[test]
fn escape_closes_only_the_hint_inside_a_dialog() {
    let mut rt = runtime();
    for k in [Key::Tab, Key::Tab, Key::Tab, Key::Tab, Key::Enter] {
        key(&mut rt, k);
    }
    rt.frame(0.0);
    assert!(rt.state.dialog.is_open());
    assert_eq!(rt.state.tip.active(), Some("save"));
    key(&mut rt, Key::Escape);
    assert!(rt.state.dialog.is_open());
    assert!(!rt.state.tip.is_open());
    assert_eq!(rt.presented_focus_key(), Some("save"));
    hover(&mut rt, "save");
    rest(&mut rt);
    assert_eq!(rt.state.tip.active(), Some("save"));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    key(&mut rt, Key::Escape);
    assert!(rt.state.dialog.is_open());
    key(&mut rt, Key::Escape);
    assert!(!rt.state.dialog.is_open());
}

#[test]
fn losing_the_window_closes_an_open_hint_and_cancels_a_pending_one() {
    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    assert!(rt.state.tip.is_open());
    rt.window_focus(false);
    rt.frame(0.0);
    assert!(!rt.state.tip.is_open());
    rt.window_focus(true);
    rt.frame(0.0);
    assert!(!rt.state.tip.is_open());

    let mut rt = runtime();
    hover(&mut rt, "bold");
    rt.frame(0.3);
    rt.window_focus(false);
    rest(&mut rt);
    assert!(!rt.state.tip.is_open());

    let mut rt = runtime();
    hover(&mut rt, "bold");
    rest(&mut rt);
    assert!(rt.state.tip.is_open());
    rt.window_focus(false);
    linger(&mut rt);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn removing_the_trigger_leaves_nothing_open_or_pending() {
    let mut rt = runtime();
    hover(&mut rt, "bold");
    rt.frame(0.3);
    rt.update(|s, _| s.removed = true);
    rt.frame(0.0);
    rest(&mut rt);
    assert!(!rt.state.tip.is_open());

    let mut rt = runtime();
    hover(&mut rt, "bold");
    rest(&mut rt);
    rt.update(|s, _| s.removed = true);
    linger(&mut rt);
    assert!(!rt.state.tip.is_open());

    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    assert!(rt.state.tip.is_open());
    rt.update(|s, _| s.removed = true);
    rt.frame(0.0);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn a_disabled_control_still_explains_itself_on_hover() {
    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    assert!(rt.state.tip.is_open());
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(!rt.state.tip.is_open());
    hover(&mut rt, "bold");
    rest(&mut rt);
    assert_eq!(rt.state.tip.active(), Some("bold"));
    away(&mut rt);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn touch_never_opens_it() {
    let mut rt = runtime();
    let (x, y) = rt.find("bold").unwrap();
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.frame(0.1);
    rt.touch(1, TouchPhase::Ended, x, y, 0.1);
    rt.frame(0.0);
    rest(&mut rt);
    assert_eq!(rt.state.presses, 1);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn the_bubble_is_hoverable_across_the_gap_but_passes_presses_below() {
    let mut rt = runtime();
    hover(&mut rt, "italic");
    rest(&mut rt);
    let [x, y, w, h] = rt.presented("italic").unwrap().0;
    let [_, top, _, height] = rt.presented("tip").unwrap().0;
    assert!((top + height + 4.0 - y).abs() < 0.5, "{top} {height} {y}");
    assert!(w > 0.0 && h > 0.0);
    rt.pointer_move(x + 30.0, y + 1.0);
    rt.frame(0.016);
    for _ in 0..8 {
        rt.pointer_move(x + 30.0, y - 2.0);
        rt.frame(0.016);
    }
    assert!(rt.state.tip.is_open(), "resting in the gap");
    rt.pointer_move(x + 30.0, y - 10.0);
    rt.frame(0.0);
    rt.frame(1.0);
    assert!(rt.state.tip.is_open());
    rt.pointer_down(x + 30.0, y - 14.0);
    rt.pointer_up(x + 30.0, y - 14.0);
    rt.frame(0.0);
    assert_eq!(rt.state.under, 1);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn moving_away_from_the_bubble_closes_without_the_linger() {
    let mut rt = runtime();
    hover(&mut rt, "bold");
    rest(&mut rt);
    rt.pointer_move(130.0, 200.0);
    rt.frame(0.0);
    rt.pointer_move(130.0, 210.0);
    rt.frame(0.001);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn closing_early_cancels_the_pending_open() {
    let mut rt = runtime();
    hover(&mut rt, "bold");
    rt.update(|s, tx| s.tip.close(Reason::Disabled, tx));
    rest(&mut rt);
    assert!(!rt.state.tip.is_open());
}

#[test]
fn wrapping_keeps_the_controls_layout() {
    struct Case {
        tip: Tooltip,
        shape: fn(El) -> El,
        column: bool,
        wrap: bool,
    }
    fn view(s: &Case, _: &mut Cx<Case>) -> El {
        let mut control = (s.shape)(el().key("control").child(el().size(20.0, 10.0)));
        if s.wrap {
            control = s.tip.trigger("control", control, |s: &mut Case| &mut s.tip);
        }
        let parent = if s.column { col() } else { row() };
        parent
            .size(300.0, 200.0)
            .child(el().size(50.0, 20.0))
            .child(control)
            .child(el().size(50.0, 20.0))
    }
    let shapes: [fn(El) -> El; 6] = [
        |e| e.size(60.0, 30.0),
        |e| e.h(30.0).w_full(),
        |e| e.h(30.0).grow(1.0),
        |e| e.h(30.0).min_w(50.0).shrink(),
        |e| e.absolute(12.0, 9.0).size(40.0, 20.0),
        |e| e.w(80.0).mt(6.0).padding(5.0),
    ];
    for (at, shape) in shapes.into_iter().enumerate() {
        for column in [false, true] {
            let [bare, wrapped] = [false, true].map(|wrap| {
                let case = Case {
                    tip: Tooltip::new("tip"),
                    shape,
                    column,
                    wrap,
                };
                let mut rt = Runtime::new(case, view, (300.0, 200.0), Env::default());
                rt.frame(0.0);
                rt.presented("control").unwrap().0
            });
            assert_eq!(wrapped, bare, "shape {at}, column {column}");
        }
    }
}
