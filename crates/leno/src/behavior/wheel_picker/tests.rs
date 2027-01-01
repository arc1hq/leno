use super::*;

const ROW: f32 = 40.0;

fn wheel(count: usize, selected: usize) -> WheelPicker {
    let mut wheel = WheelPicker::new(count, selected);
    wheel.measure(ROW, 5);
    wheel
}

fn disable(wheel: &mut WheelPicker, off: &[usize]) {
    let count = wheel.enabled.len();
    wheel.set_options(count, |index| !off.contains(&index), Ms(0));
}

/// Sends a frame every 16 ms until the wheel rests.
fn rest(wheel: &mut WheelPicker, mut now: Ms) -> Vec<Effect> {
    let mut effects = vec![];
    while wheel.moving() {
        now = now.after(Ms(16));
        effects.extend(wheel.on(Input::Tick, now));
        assert!(now < Ms(10_000), "never rests");
    }
    effects
}

fn centered(wheel: &WheelPicker) -> usize {
    wheel
        .visible()
        .min_by(|a, b| a.offset.abs().total_cmp(&b.offset.abs()))
        .unwrap()
        .index
}

/// Presses, moves in even steps of 10 ms and lets go after `hold`.
fn swipe(wheel: &mut WheelPicker, by: f32, steps: u16, hold: Ms) -> (Vec<Effect>, Ms) {
    let mut now = Ms(0);
    let mut effects = wheel.on(Input::Down { at: 0.0 }, now);
    for step in 1..=steps {
        now = now.after(Ms(10));
        let at = by * f32::from(step) / f32::from(steps);
        effects.extend(wheel.on(Input::Move { at }, now));
    }
    now = now.after(hold);
    effects.extend(wheel.on(Input::Up, now));
    (effects, now)
}

#[test]
fn a_slow_drag_selects_what_passes_and_commits_where_it_rests() {
    let mut wheel = wheel(10, 2);
    let (effects, now) = swipe(&mut wheel, -90.0, 9, Ms(500));
    assert_eq!(effects, [Effect::Select(3), Effect::Select(4)]);
    assert_eq!(rest(&mut wheel, now), [Effect::Commit(4)]);
    assert_eq!(centered(&wheel), 4);
}

#[test]
fn a_flick_coasts_past_where_the_pointer_let_go_and_slows_down_evenly() {
    let mut wheel = wheel(100, 10);
    let (effects, mut now) = swipe(&mut wheel, -100.0, 10, Ms(0));
    let Some(Effect::Select(target)) = effects.last().copied() else {
        unreachable!("{effects:?}");
    };
    assert!((17..=20).contains(&target), "{target}");
    let mut last = (wheel.position, f64::INFINITY);
    while wheel.moving() {
        now = now.after(Ms(16));
        wheel.on(Input::Tick, now);
        let gone = wheel.position - last.0;
        assert!(gone > -0.02 && gone < last.1 + 0.02, "{gone}");
        last = (wheel.position, gone);
    }
    assert_eq!(wheel.selected(), Some(target));
}

#[test]
fn a_drag_past_an_end_resists_and_returns() {
    let mut wheel = wheel(5, 0);
    wheel.on(Input::Down { at: 0.0 }, Ms(0));
    wheel.on(Input::Move { at: 400.0 }, Ms(500));
    assert!(wheel.position < -1.0 && wheel.position > -5.0);
    assert_eq!(wheel.on(Input::Up, Ms(900)), []);
    assert_eq!(rest(&mut wheel, Ms(900)), []);
    assert_eq!(centered(&wheel), 0);
}

#[test]
fn a_press_picks_the_option_under_it() {
    let mut wheel = wheel(10, 2);
    wheel.on(Input::Down { at: ROW * 1.6 }, Ms(0));
    wheel.on(
        Input::Move {
            at: ROW * 1.6 + 2.0,
        },
        Ms(10),
    );
    assert_eq!(wheel.on(Input::Up, Ms(20)), [Effect::Select(4)]);
    assert_eq!(rest(&mut wheel, Ms(20)), [Effect::Commit(4)]);

    disable(&mut wheel, &[5]);
    wheel.on(Input::Down { at: ROW }, Ms(0));
    assert_eq!(wheel.on(Input::Up, Ms(20)), []);
    wheel.on(Input::Down { at: ROW * 9.0 }, Ms(0));
    assert_eq!(wheel.on(Input::Up, Ms(20)), []);
    assert!(!wheel.moving());
}

#[test]
fn a_press_on_a_turning_wheel_stops_it_there() {
    let mut wheel = wheel(100, 10);
    let (effects, now) = swipe(&mut wheel, -100.0, 10, Ms(0));
    let now = now.after(Ms(100));
    wheel.on(Input::Down { at: 60.0 }, now);
    let stopped = wheel.position;
    let effects_up = wheel.on(Input::Up, now.after(Ms(50)));
    let near = wheel.selected().unwrap();
    assert!((real(slot_of(near)) - stopped).abs() <= 0.5);
    assert_ne!(effects.last(), effects_up.last());
    assert_eq!(rest(&mut wheel, now.after(Ms(50))), [Effect::Commit(near)]);
}

#[test]
fn cancel_puts_the_option_from_before_the_press_back() {
    let mut wheel = wheel(10, 2);
    wheel.on(Input::Down { at: 0.0 }, Ms(0));
    wheel.on(Input::Move { at: -130.0 }, Ms(100));
    assert_eq!(wheel.selected(), Some(5));
    assert!(wheel.dragging());
    assert_eq!(wheel.on(Input::Cancel, Ms(110)), [Effect::Select(2)]);
    assert_eq!(rest(&mut wheel, Ms(110)), [], "nothing new to commit");
    assert_eq!(centered(&wheel), 2);
}

#[test]
fn cancel_ends_a_scroll_where_the_wheel_last_rested() {
    let mut wheel = wheel(10, 4);
    wheel.on(Input::Wheel { delta: 2.0 * ROW }, Ms(0));
    assert_eq!(wheel.selected(), Some(6));
    let back = wheel.on(Input::Cancel, Ms(20));
    assert_eq!(back, [Effect::Select(4)]);
    assert_eq!(wheel.wake_at(), None);
    // The app's value counts again.
    wheel.set(2, Ms(30));
    assert_eq!(rest(&mut wheel, Ms(30)), []);
    assert_eq!(wheel.selected(), Some(2));
}

#[test]
fn scrolling_settles_once_it_is_quiet() {
    let mut wheel = wheel(10, 2);
    assert_eq!(
        wheel.on(Input::Wheel { delta: 30.0 }, Ms(0)),
        [Effect::Select(3)]
    );
    wheel.on(Input::Wheel { delta: 2.0 }, Ms(50));
    assert_eq!(wheel.wake_at(), Some(Ms(170)));
    assert_eq!(wheel.on(Input::Tick, Ms(169)), []);
    assert!(!wheel.moving());
    wheel.on(Input::Tick, Ms(170));
    assert_eq!((wheel.moving(), wheel.wake_at()), (true, None));
    assert_eq!(rest(&mut wheel, Ms(170)), [Effect::Commit(3)]);

    wheel.on(Input::Wheel { delta: 9999.0 }, Ms(5000));
    assert_eq!(wheel.selected(), Some(9));
}

#[test]
fn keys_and_notches_move_past_disabled_options() {
    let mut wheel = wheel(12, 2);
    disable(&mut wheel, &[0, 3, 4, 11]);
    for (input, selected) in [
        (Input::Key(Nav::Next), 5),
        (Input::Key(Nav::Previous), 2),
        (Input::Key(Nav::Previous), 1),
        (Input::Key(Nav::Previous), 1),
        (Input::Key(Nav::PageDown), 5),
        (Input::Key(Nav::Last), 10),
        (Input::Key(Nav::Next), 10),
        (Input::Key(Nav::PageUp), 6),
        (Input::Key(Nav::First), 1),
        (Input::Step(2), 5),
        (Input::Step(-99), 1),
        (Input::Pick(7), 7),
        (Input::Pick(3), 7),
        (Input::Pick(99), 7),
    ] {
        wheel.on(input, Ms(0));
        assert_eq!(wheel.selected(), Some(selected), "{input:?}");
    }
    assert_eq!(rest(&mut wheel, Ms(0)), [Effect::Commit(7)]);
}

#[test]
fn a_release_on_a_disabled_option_goes_to_the_closer_neighbor() {
    for (by, expected) in [(-88.0, 5), (-72.0, 3)] {
        let mut wheel = wheel(10, 2);
        disable(&mut wheel, &[4]);
        swipe(&mut wheel, by, 9, Ms(500));
        assert_eq!(wheel.selected(), Some(expected), "{by}");
    }
    let mut none = wheel(3, 1);
    disable(&mut none, &[0, 1, 2]);
    let (effects, now) = swipe(&mut none, -40.0, 4, Ms(500));
    assert_eq!(effects, []);
    rest(&mut none, now);
    assert_eq!(centered(&none), 1);
}

#[test]
fn a_looping_wheel_goes_on_past_its_last_option() {
    let mut wheel = wheel(12, 11).looping(true);
    let seen: Vec<_> = wheel.visible().map(|option| option.index).collect();
    assert_eq!(seen, [9, 10, 11, 0, 1]);
    wheel.on(Input::Key(Nav::Next), Ms(0));
    assert_eq!(wheel.selected(), Some(0));
    wheel.on(Input::Tick, Ms(60));
    assert!(wheel.position > 11.0, "turns on instead of back");
    rest(&mut wheel, Ms(60));
    assert_eq!(centered(&wheel), 0);

    wheel.on(Input::Key(Nav::PageUp), Ms(0));
    assert_eq!(wheel.selected(), Some(8));
    rest(&mut wheel, Ms(0));
    swipe(&mut wheel, -40.0 * 13.0, 50, Ms(500));
    assert_eq!(wheel.selected(), Some(9));
}

#[test]
fn a_looping_wheel_with_too_few_options_shows_none_twice() {
    for count in 0..12 {
        let mut wheel = wheel(count, 0).looping(true);
        for delta in [0.0, 17.0, 21.0, 90.0] {
            wheel.on(Input::Wheel { delta }, Ms(0));
            let mut seen: Vec<_> = wheel.visible().map(|option| option.index).collect();
            let all = seen.len();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), all, "{count} {delta}");
        }
    }
}

#[test]
fn a_refused_option_passes_and_the_wheel_turns_back() {
    let mut wheel = wheel(10, 2);
    let even = |index: usize| index.is_multiple_of(2);
    wheel.on_if(Input::Down { at: 0.0 }, Ms(0), even);
    assert_eq!(wheel.on_if(Input::Move { at: -40.0 }, Ms(200), even), []);
    assert_eq!(wheel.on_if(Input::Up, Ms(900), even), []);
    assert_eq!(rest(&mut wheel, Ms(900)), []);
    assert_eq!((wheel.selected(), centered(&wheel)), (Some(2), 2));
    assert_eq!(wheel.on_if(Input::Key(Nav::Next), Ms(900), even), []);
    assert!(!wheel.moving());
}

#[test]
fn a_value_from_the_app_turns_the_wheel_without_effects() {
    let mut wheel = wheel(10, 2);
    wheel.set(6, Ms(0));
    assert!(wheel.moving());
    assert_eq!(rest(&mut wheel, Ms(0)), []);
    assert_eq!(centered(&wheel), 6);

    wheel.on(Input::Down { at: 0.0 }, Ms(0));
    wheel.set(1, Ms(0));
    assert_eq!(wheel.selected(), Some(6), "a hand on the wheel goes first");
}

#[test]
fn without_animation_it_jumps_and_commits_at_once() {
    let mut wheel = wheel(10, 2);
    wheel.set_animated(false);
    let effects = wheel.on(Input::Key(Nav::Next), Ms(0));
    assert_eq!(effects, [Effect::Select(3), Effect::Commit(3)]);
    assert!(!wheel.moving());
}

#[test]
fn a_shorter_month_moves_the_day_back() {
    let mut days = wheel(31, 30);
    assert_eq!(days.set_options(28, |_| true, Ms(0)), Some(27));
    assert_eq!(centered(&days), 27);
    assert_eq!(days.set_options(31, |_| true, Ms(0)), None);
    assert_eq!(days.selected(), Some(27));

    days.on(Input::Down { at: 0.0 }, Ms(0));
    days.on(Input::Move { at: 10.0 }, Ms(500));
    assert_eq!(days.set_options(20, |_| true, Ms(500)), Some(19));
    days.on(Input::Move { at: 12.0 }, Ms(510));
    days.on(Input::Cancel, Ms(520));
    rest(&mut days, Ms(520));
    assert_eq!(centered(&days), 19);

    assert_eq!(days.set_options(0, |_| true, Ms(0)), None);
    assert_eq!(days.selected(), None);
    assert_eq!(days.visible().count(), 0);
    assert_eq!(days.on(Input::Key(Nav::Next), Ms(0)), []);
}

#[test]
fn a_turn_says_where_it_goes_and_how_a_spring_gets_there() {
    let mut wheel = WheelPicker::new(60, 10);
    wheel.measure(20.0, 5);
    assert_eq!((wheel.turn(), wheel.position()), (None, 10.0));
    wheel.on(Input::Step(3), Ms(0));
    let turn = wheel.turn().unwrap();
    assert_eq!((turn.to, turn.speed), (13.0, 0.0));
    let way: Vec<_> = wheel.on_the_way().map(|option| option.index).collect();
    assert_eq!(way, (7..=16).collect::<Vec<_>>());
    let spring = crate::util::gesture::Spring::new(turn.response.into(), 1.0, -3.0, 0.0).unwrap();
    wheel.on(Input::Tick, Ms(120));
    let (away, _) = spring.sample(120.0);
    assert!((f64::from(wheel.position()) - 13.0 - away).abs() < 1e-4);
    wheel.on(Input::Down { at: 0.0 }, Ms(130));
    assert_eq!(wheel.turn(), None);
}

#[test]
fn typing_finds_numbers_with_and_without_zeros() {
    let hours: Vec<String> = (0..24).map(|hour| format!("{hour:02}")).collect();
    let labels: Vec<_> = hours.iter().map(|hour| Some(hour.as_str())).collect();
    let typed = |keys: &str| {
        let (mut typed, mut at) = (Typed::default(), Some(12));
        for (n, c) in (0_u32..).zip(keys.chars()) {
            at = typed.key(c, Ms(u64::from(n) * 100), &labels, at).or(at);
        }
        at
    };
    assert_eq!(typed("9"), Some(9));
    assert_eq!(typed("05"), Some(5));
    assert_eq!(typed("0"), Some(0));
    assert_eq!(typed("21"), Some(21));
    let halves = [Some("AM"), None, Some("PM")];
    assert_eq!(Typed::default().key('p', Ms(0), &halves, Some(0)), Some(2));
}
