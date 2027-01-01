use super::*;
use rune::{Cx, Env, Runtime, col, row};

struct State {
    area: Area,
    /// The handler puts back anything above this on the vertical axis.
    ceiling: f32,
    commits: Vec<[f32; 2]>,
}

fn handle(s: &mut State, event: Event, tx: &mut Tx) {
    let committed = s.area.on(event, tx);
    let [x, y] = s.area.value();
    if y > s.ceiling {
        s.area.set([x, s.ceiling]);
    }
    if committed {
        s.commits.push(s.area.value());
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let [x, y] = s.area.position();
    let [pan, gain] = s.area.value();
    let dot = row()
        .absolute(x * 200.0 - 10.0, y * 100.0 - 10.0)
        .size(20.0, 20.0)
        .label("Pan and gain");
    let dot = thumb(dot, &s.area, format!("Pan {pan}, gain {gain}"), handle);
    let surface = row().size(200.0, 100.0).label("Mix").child(dot);
    col()
        .px(20.0)
        .py(20.0)
        .child(control(surface, &s.area, handle))
        .child(row().key("after").size(20.0, 20.0).focusable(true))
}

fn runtime(change: impl FnOnce(&mut State)) -> Runtime<State> {
    let axis = Steps::new(0.0, 100.0, 0.0);
    let mut state = State {
        area: Area::new("mix", [50.0, 50.0], axis, axis),
        ceiling: 100.0,
        commits: Vec::new(),
    };
    change(&mut state);
    let mut rt = Runtime::new(state, view, (300.0, 200.0), Env::default());
    rt.frame(0.0);
    rt
}

/// The point on the surface that stands for this value.
fn at(x: f32, y: f32) -> (f32, f32) {
    (20.0 + x * 2.0, 120.0 - y)
}

fn press(rt: &mut Runtime<State>, key: impl Into<KeyEvent>) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn close([x, y]: [f32; 2], to: [f32; 2]) -> bool {
    (x - to[0]).abs() < 0.01 && (y - to[1]).abs() < 0.01
}

#[test]
fn a_press_moves_the_thumb_and_a_drag_follows_past_the_edges() {
    let mut rt = runtime(|_| {});
    let (x, y) = at(20.0, 70.0);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    assert!(close(rt.state.area.value(), [20.0, 70.0]));
    assert!(rt.state.area.dragging() && rt.state.commits.is_empty());
    rt.pointer_move(290.0, 190.0);
    rt.pointer_up(290.0, 190.0);
    rt.frame(0.0);
    assert_eq!(rt.state.commits, [[100.0, 0.0]]);
    // A press that changes nothing commits nothing, also on the half of the
    // thumb that hangs outside the surface.
    rt.pointer_down(225.0, 125.0);
    rt.frame(0.0);
    assert!(rt.state.area.dragging());
    rt.pointer_up(225.0, 125.0);
    rt.frame(0.0);
    assert!(!rt.state.area.dragging());
    assert_eq!(rt.state.commits.len(), 1);
    rt.pointer_down(215.0, 115.0);
    rt.pointer_up(215.0, 115.0);
    rt.frame(0.0);
    assert!(!rt.state.area.dragging(), "both arrived in one frame");
    assert!(close(rt.state.area.value(), [97.5, 5.0]));
    press(&mut rt, Key::End);
    assert_eq!(rt.state.commits.len(), 3, "the press focused it");
}

#[test]
fn escape_and_disabling_put_the_value_back() {
    let mut rt = runtime(|_| {});
    let (x, y) = at(80.0, 10.0);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    press(&mut rt, Key::Right);
    assert!(close(rt.state.area.value(), [80.0, 10.0]));
    press(&mut rt, Key::Escape);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.area.value(), [50.0, 50.0]);

    rt.pointer_down(x, y);
    rt.update(|s, _| s.area.disabled = true);
    rt.frame(0.0);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.update(|s, tx| {
        s.area.on(Event::Up, tx);
    });
    assert_eq!(rt.state.area.value(), [50.0, 50.0]);
    assert!(!rt.state.area.dragging() && rt.state.commits.is_empty());
}

#[test]
fn the_keyboard_reaches_every_value() {
    let mut rt = runtime(|_| {});
    press(&mut rt, Key::Tab);
    let shift = |key| {
        let mut event = KeyEvent::from(key);
        event.mods.shift = true;
        event
    };
    for (key, value) in [
        (Key::Right.into(), [51.0, 50.0]),
        (Key::Left.into(), [50.0, 50.0]),
        (Key::Up.into(), [50.0, 51.0]),
        (Key::Down.into(), [50.0, 50.0]),
        (shift(Key::Right), [60.0, 50.0]),
        (shift(Key::Down), [60.0, 40.0]),
        (Key::PageUp.into(), [60.0, 50.0]),
        (Key::PageDown.into(), [60.0, 40.0]),
        (Key::Home.into(), [0.0, 40.0]),
        (Key::End.into(), [100.0, 40.0]),
    ] {
        press(&mut rt, key);
        assert_eq!(rt.state.commits.last(), Some(&value));
    }
    let commits = rt.state.commits.len();
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.commits.len(), commits);
}

#[test]
fn right_to_left_mirrors_the_horizontal_axis() {
    use rune::rune_a11y::Action;
    let mut rt = runtime(|s| s.area.rtl = true);
    let (x, y) = at(20.0, 70.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(close(rt.state.area.value(), [80.0, 70.0]));
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.area.value(), [81.0, 70.0]);
    assert!(rt.accessibility_action("mix-thumb", Action::Increment, None));
    rt.frame(0.0);
    assert_eq!(rt.state.area.value(), [82.0, 70.0]);
}

#[test]
fn the_app_can_refuse_or_adjust_a_change() {
    let mut rt = runtime(|s| s.ceiling = 50.0);
    let (x, y) = at(70.0, 90.0);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    assert!(rt.state.area.dragging());
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(close(rt.state.area.value(), [70.0, 50.0]));
}

#[test]
fn a_disabled_area_is_inert_and_a_read_only_one_takes_focus() {
    for (disabled, read_only) in [(true, false), (false, true)] {
        let mut rt = runtime(|s| {
            s.area.disabled = disabled;
            s.area.read_only = read_only;
        });
        let (x, y) = at(20.0, 70.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::End);
        assert_eq!(rt.state.area.value(), [50.0, 50.0]);
        let tree = rt.accessibility_tree();
        let focus = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
        let focused = focus.and_then(|(_, node)| node.author_id());
        assert_eq!(focused == Some("mix-thumb"), read_only);
    }
}

#[test]
fn the_thumb_is_a_named_slider_that_says_both_numbers() {
    use rune::rune_a11y::{Action, ActionData, Role};
    let mut rt = runtime(|_| {});
    let tree = rt.accessibility_tree();
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("mix-thumb"))
        .unwrap();
    assert_eq!(node.role(), Role::Slider);
    assert_eq!(node.label(), Some("Pan and gain"));
    assert_eq!(node.value(), Some("Pan 50, gain 50"));
    assert_eq!(node.numeric_value(), Some(50.0));
    let set = Some(ActionData::NumericValue(30.0));
    assert!(rt.accessibility_action("mix-thumb", Action::SetValue, set));
    rt.frame(0.0);
    assert_eq!(rt.state.commits, [[30.0, 50.0]]);
}
