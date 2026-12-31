use super::*;
use rune::{Cx, Env, Runtime, col, row};

struct State {
    slider: Slider,
    commits: usize,
}

fn handle(s: &mut State, event: Event, tx: &mut Tx) {
    if s.slider.on(event, tx) {
        s.commits += 1;
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let slider = &s.slider;
    let mut track = control(row().size(200.0, 40.0).label("Price"), slider, handle);
    for at in 0..slider.values.len() {
        track = track.child(thumb(
            row()
                .absolute(slider.fraction(at).unwrap() * 200.0 - 5.0, 10.0)
                .size(10.0, 20.0)
                .label(format!("Price {at}")),
            slider,
            at,
            handle,
        ));
    }
    col().child(track)
}

fn runtime() -> Runtime<State> {
    let slider = Slider::new(
        "price",
        Steps::new(0.0, 100.0, 5.0).min_steps_between(1),
        [20.0, 60.0],
    );
    let mut rt = Runtime::new(
        State { slider, commits: 0 },
        view,
        (240.0, 80.0),
        Env::default(),
    );
    rt.frame(0.0);
    rt
}

#[test]
fn dragging_keeps_the_original_thumb_and_escape_restores_pushed_neighbors() {
    let mut rt = runtime();
    rt.pointer_down(50.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [25.0, 60.0]);
    rt.pointer_move(160.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [80.0, 85.0]);
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 60.0]);
    assert_eq!(rt.state.commits, 0);
}

#[test]
fn pressing_the_track_focuses_the_nearest_thumb_for_steps_and_limits() {
    let mut rt = runtime();
    rt.pointer_down(150.0, 20.0);
    rt.pointer_up(150.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 75.0]);
    rt.key(KeyEvent::from(Key::Left));
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 70.0]);
    rt.key(KeyEvent::from(Key::Home));
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 25.0]);
    assert_eq!(rt.state.commits, 3);
}

#[test]
fn assistive_actions_observe_each_thumbs_own_range() {
    use rune::rune_a11y::{Action, ActionData};
    let mut rt = runtime();
    let key = rt.state.slider.thumb_key(0);
    let tree = rt.accessibility_tree();
    let (_, low) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(&key))
        .unwrap();
    assert_eq!(low.max_numeric_value(), Some(55.0));
    assert!(rt.accessibility_action(
        &key,
        Action::SetValue,
        Some(ActionData::NumericValue(100.0))
    ));
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [55.0, 60.0]);
    assert!(rt.accessibility_action(&key, Action::Decrement, None));
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [50.0, 60.0]);
}

#[test]
fn stacked_thumbs_split_in_the_direction_of_first_motion() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.slider.steps = Steps::new(0.0, 100.0, 1.0);
        s.slider.values = vec![50.0, 50.0];
    });
    rt.frame(0.0);
    rt.pointer_down(100.0, 20.0);
    rt.pointer_move(20.0, 20.0);
    rt.pointer_up(20.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [10.0, 50.0]);
    assert_eq!(rt.state.commits, 1);
}

#[test]
fn dragging_a_thumb_outside_the_track_reaches_the_end() {
    let mut rt = runtime();
    let (x, y) = rt.find("price-thumb-1").unwrap();
    rt.pointer_down(x + 4.0, y);
    rt.pointer_move(x + 16.0, y);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 65.0]);
    rt.pointer_move(235.0, y);
    rt.pointer_up(235.0, y);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 100.0]);
    assert_eq!(rt.state.commits, 1);
}

#[test]
fn impossible_spacing_never_pushes_a_thumb_outside_the_track() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.slider.steps = Steps::new(0.0, 100.0, 10.0).min_steps_between(11);
        s.slider.values = vec![0.0, 100.0];
    });
    rt.frame(0.0);
    rt.pointer_down(140.0, 20.0);
    rt.pointer_up(140.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [0.0, 100.0]);
    assert_eq!(rt.state.commits, 0);
}

#[test]
fn keyboard_input_during_a_drag_cannot_commit_a_cancelled_preview() {
    let mut rt = runtime();
    rt.pointer_down(50.0, 20.0);
    rt.pointer_move(80.0, 20.0);
    rt.frame(0.0);
    rt.key(Key::Right.into());
    rt.frame(0.0);
    rt.key(Key::Escape.into());
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 60.0]);
    assert_eq!(rt.state.commits, 0);
}

#[test]
fn invalid_bounds_do_not_panic_or_mutate_values() {
    let mut rt = runtime();
    rt.update(|s, _| s.slider.steps = Steps::new(f32::NAN, f32::NAN, 1.0));
    rt.frame(0.0);
    rt.pointer_down(80.0, 20.0);
    rt.pointer_up(80.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 60.0]);
    assert_eq!(rt.state.commits, 0);
}

#[test]
fn an_inset_maps_the_shorter_travel_on_the_track_and_the_thumb() {
    let mut rt = runtime();
    rt.update(|s, _| s.slider.inset = 20.0);
    rt.frame(0.0);
    // 160 points of travel start 20 points in.
    rt.pointer_down(140.0, 20.0);
    rt.pointer_up(140.0, 20.0);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 75.0]);
    let (x, y) = rt.find("price-thumb-1").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x - 40.0, y);
    rt.pointer_up(x - 40.0, y);
    rt.frame(0.0);
    assert_eq!(rt.state.slider.values, [20.0, 50.0]);
}
