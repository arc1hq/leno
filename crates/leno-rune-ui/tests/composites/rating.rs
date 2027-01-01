use crate::support::{chord, click_at, close, focused, node, point, press, rect};
use leno_rune_ui::{
    Density, Rating, Theme,
    rating::{Input, Model, Scale},
    theme,
};
use rune::{
    Cx, Direction, El, Env, Key, Mods, Runtime, Tx, col,
    rune_a11y::{Action, Role},
};

struct App {
    style: Theme,
    model: Model,
    score: Option<f32>,
    changes: Vec<Option<f32>>,
    refuse: bool,
    gone: bool,
}

fn rate(s: &mut App, input: Input, tx: &mut Tx) {
    if let Some(change) = s.model.on(input, s.score, tx) {
        s.changes.push(change.score);
        if !s.refuse {
            s.score = change.score;
        }
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let dir = if s.model.rtl {
        Direction::Rtl
    } else {
        Direction::Ltr
    };
    let mut page = col().dir(dir).w_full().padding(50.0);
    if !s.gone {
        let rating = Rating::new(s.style, "Your rating");
        page = page.child(rating.build(&s.model, s.score, rate));
    }
    page.child(Rating::new(s.style, "Average").display("average", 3.7, 5))
}

fn runtime(scale: Scale, change: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        model: Model::new("rating", scale),
        score: Some(2.0),
        changes: Vec::new(),
        refuse: false,
        gone: false,
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (480.0, 300.0), Env::default());
    rt.frame(0.0);
    rt
}

/// A point at a score, a little before its end.
fn at(rt: &Runtime<App>, score: f32) -> (f32, f32) {
    let [x, y, w, h] = rect(rt, "rating");
    let along = w * ((score - 0.1) / 5.0);
    let x = if rt.state.model.rtl {
        x + w - along
    } else {
        x + along
    };
    (x, y + h / 2.0)
}

/// How many stars are filled, from what is drawn.
fn drawn(rt: &Runtime<App>) -> f32 {
    let height = rect(rt, "rating")[3];
    let widths = (0..5).map(|at| rect(rt, &format!("rating-fill-{at}"))[2]);
    widths.sum::<f32>() / height
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}

const AWAY: (f32, f32) = (5.0, 5.0);

#[test]
fn the_pointer_previews_and_a_press_picks() {
    let mut rt = runtime(Scale::new(5), |_| {});
    assert!(near(drawn(&rt), 2.0));
    let four = at(&rt, 4.0);
    point(&mut rt, four);
    assert!(near(drawn(&rt), 4.0));
    assert_eq!(rt.state.score, Some(2.0));
    point(&mut rt, AWAY);
    assert!(near(drawn(&rt), 2.0), "the saved score comes back");
    click_at(&mut rt, four);
    assert_eq!(rt.state.changes, [Some(4.0)]);
    assert_eq!(focused(&rt), "rating");
    click_at(&mut rt, four);
    assert_eq!(rt.state.score, Some(4.0), "only a clearable score goes");
}

#[test]
fn halves_and_a_mirrored_row_follow_the_pointer() {
    let mut rt = runtime(Scale::new(5).half(true), |s| s.model.rtl = true);
    let half = at(&rt, 3.5);
    click_at(&mut rt, half);
    assert_eq!(rt.state.score, Some(3.5));
    let ([x, _, w, _], star) = (rect(&rt, "rating"), rect(&rt, "rating-fill-0"));
    assert!(star[0] > x + w / 2.0);
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.score, Some(4.0));
}

#[test]
fn a_drag_changes_the_preview_and_escape_puts_it_back() {
    let mut rt = runtime(Scale::new(5), |_| {});
    let (one, five) = (at(&rt, 1.0), at(&rt, 5.0));
    point(&mut rt, one);
    rt.pointer_down(one.0, one.1);
    point(&mut rt, five);
    assert!(near(drawn(&rt), 5.0));
    press(&mut rt, Key::Escape);
    assert!(near(drawn(&rt), 2.0), "{}", drawn(&rt));
    rt.pointer_up(five.0, five.1);
    rt.frame(0.0);
    assert_eq!(rt.state.changes, []);
    point(&mut rt, one);
    rt.pointer_down(one.0, one.1);
    point(&mut rt, five);
    rt.pointer_up(five.0, five.1);
    rt.frame(0.0);
    assert_eq!(rt.state.changes, [Some(5.0)]);
    rt.pointer_down(one.0, one.1);
    point(&mut rt, (400.0, 250.0));
    rt.pointer_up(400.0, 250.0);
    rt.frame(0.0);
    assert_eq!(rt.state.score, Some(5.0), "released away from the stars");
    assert!(near(drawn(&rt), 5.0));
}

#[test]
fn keys_move_by_a_step_or_a_star_and_stop_at_the_ends() {
    let mut rt = runtime(Scale::new(5).half(true), |_| {});
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "rating");
    for (key, score) in [
        (Key::Right, 2.5),
        (Key::Up, 3.0),
        (Key::Left, 2.5),
        (Key::PageUp, 3.5),
        (Key::End, 5.0),
        (Key::Right, 5.0),
        (Key::Home, 0.5),
        (Key::Delete, 0.5),
    ] {
        press(&mut rt, key.clone());
        assert_eq!(rt.state.score, Some(score), "{key:?}");
    }
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    chord(&mut rt, Key::Right, shift);
    assert_eq!(rt.state.score, Some(1.5));
}

#[test]
fn a_clearable_score_can_be_removed() {
    let mut rt = runtime(Scale::new(5).clearable(true), |_| {});
    let two = at(&rt, 2.0);
    click_at(&mut rt, two);
    assert_eq!(rt.state.score, None);
    assert!(near(drawn(&rt), 0.0), "the stars empty at once");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.score, Some(2.0));
    press(&mut rt, Key::Backspace);
    assert_eq!(rt.state.score, None);
    assert_eq!(node(&rt, "rating").value(), Some("No rating"));
}

#[test]
fn a_refused_score_keeps_the_saved_one() {
    let mut rt = runtime(Scale::new(5), |s| s.refuse = true);
    let four = at(&rt, 4.0);
    click_at(&mut rt, four);
    assert_eq!(rt.state.changes, [Some(4.0)]);
    point(&mut rt, AWAY);
    assert!(near(drawn(&rt), 2.0));
}

#[test]
fn it_reads_as_one_slider_and_the_average_as_a_meter() {
    let mut rt = runtime(Scale::new(5), |_| {});
    let slider = node(&rt, "rating");
    assert_eq!(slider.role(), Role::Slider);
    assert_eq!(slider.label(), Some("Your rating"));
    assert_eq!(slider.value(), Some("2 of 5 stars"));
    assert_eq!(slider.numeric_value(), Some(2.0));
    assert_eq!(slider.max_numeric_value(), Some(5.0));
    assert!(slider.supports_action(Action::Increment));
    let average = node(&rt, "average");
    assert_eq!(average.role(), Role::Meter);
    assert_eq!(average.value(), Some("3.7 of 5 stars"));
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    assert_ne!(focused(&rt), "average");
}

#[test]
fn a_disabled_or_removed_rating_drops_the_press() {
    let mut rt = runtime(Scale::new(5), |_| {});
    let four = at(&rt, 4.0);
    point(&mut rt, four);
    rt.pointer_down(four.0, four.1);
    rt.update(|s, _| s.model.disabled = true);
    rt.frame(0.0);
    assert!(near(drawn(&rt), 2.0));
    rt.pointer_up(four.0, four.1);
    click_at(&mut rt, four);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.changes, []);
    assert!(node(&rt, "rating").is_disabled());

    rt.update(|s, _| s.model.disabled = false);
    rt.frame(0.0);
    point(&mut rt, four);
    rt.pointer_down(four.0, four.1);
    rt.update(|s, _| s.gone = true);
    rt.frame(0.0);
    rt.pointer_up(four.0, four.1);
    rt.update(|s, _| s.gone = false);
    rt.frame(0.0);
    point(&mut rt, AWAY);
    assert!(near(drawn(&rt), 2.0), "{}", drawn(&rt));
    assert_eq!(rt.state.changes, []);
}

#[test]
fn density_sets_the_size_of_the_stars() {
    let mut rt = runtime(Scale::new(5), |_| {});
    let [_, _, w, h] = rect(&rt, "rating");
    assert!(close(w, 120.0) && close(h, 20.0), "{w} {h}");
    rt.update(|s, _| s.style.density = Density::Compact);
    rt.frame(0.0);
    let [_, _, w, h] = rect(&rt, "rating");
    assert!(close(w, 90.0) && close(h, 16.0), "{w} {h}");
}

#[test]
fn a_key_shows_its_score_below_a_resting_pointer() {
    let mut rt = runtime(Scale::new(5), |_| {});
    let (one, four) = (at(&rt, 1.0), at(&rt, 4.0));
    point(&mut rt, four);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.score, Some(3.0));
    assert!(near(drawn(&rt), 3.0), "{}", drawn(&rt));
    point(&mut rt, one);
    assert!(near(drawn(&rt), 1.0), "another star previews");
    point(&mut rt, four);
    assert!(near(drawn(&rt), 4.0));
}

#[test]
fn the_app_can_read_the_preview() {
    let mut rt = runtime(Scale::new(5), |_| {});
    let (one, four) = (at(&rt, 1.0), at(&rt, 4.0));
    let previewing = |rt: &Runtime<App>| rt.state.model.previewing();
    assert_eq!(previewing(&rt), None);
    point(&mut rt, four);
    assert_eq!(previewing(&rt), Some(4.0));
    point(&mut rt, AWAY);
    assert_eq!(previewing(&rt), None);

    point(&mut rt, one);
    rt.pointer_down(one.0, one.1);
    point(&mut rt, four);
    assert_eq!(previewing(&rt), Some(4.0));
    press(&mut rt, Key::Escape);
    assert_eq!(previewing(&rt), None);
    rt.pointer_up(four.0, four.1);
    point(&mut rt, AWAY);

    point(&mut rt, four);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    assert_eq!(previewing(&rt), None, "a key shows its score");

    point(&mut rt, one);
    assert_eq!(previewing(&rt), Some(1.0));
    rt.update(|s, _| s.model.disabled = true);
    assert_eq!(previewing(&rt), None);
}
