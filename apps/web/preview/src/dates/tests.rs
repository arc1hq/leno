use crate::{DEMOS, State, samples, view};
use leno_rune_ui::calendar::{DateRange, Value};
use leno_rune_ui::wheel_picker::Model as Wheel;
use rune::{Env, Key, Runtime};

type Rt = Runtime<State>;

/// The stage of these demos is taller than that of the others, most of all on a phone.
fn start(slug: &str, width: f32) -> Rt {
    let demo = DEMOS.iter().copied().find(|(id, _)| *id == slug).unwrap();
    let height = if width < 600.0 { 480.0 } else { 408.0 };
    let mut rt = Runtime::new(State::new(demo), view, (width, height), Env::default());
    rt.poll = Some(crate::poll);
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Rt) {
    for _ in 0..12 {
        rt.frame(0.1);
    }
}

fn click(rt: &mut Rt, target: &str) {
    let (x, y) = rt.find(target).unwrap_or_else(|| panic!("no {target}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn press(rt: &mut Rt, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn write(rt: &mut Rt, text: &str) {
    for letter in text.chars() {
        press(rt, Key::Text(letter.to_string()));
    }
}

fn october(from: u8, to: u8) -> Value {
    samples::range(samples::day(10, from), samples::day(10, to))
}

fn fits(rt: &Rt, key: &str) {
    let (width, height) = rt.viewport();
    let [x, y, w, h] = rt.presented(key).unwrap().0;
    let fits = x >= -0.5 && y >= -0.5 && x + w <= width + 0.5 && y + h <= height + 0.5;
    assert!(fits, "{key}: {x} {y} {w} {h} in {width} {height}");
}

#[test]
fn the_calendar_shows_the_months_that_fit() {
    for (width, months) in [(264.0, 1), (343.0, 1), (640.0, 2)] {
        let mut rt = start("calendar", width);
        for _ in 0..2 {
            fits(&rt, "stay");
            let [_, _, wide, _] = rt.presented("stay").unwrap().0;
            assert_eq!(wide > 400.0, months == 2, "{width}: {wide}");
            click(&mut rt, "week-numbers");
        }
    }
}

#[test]
fn another_mode_keeps_the_days_that_still_fit() {
    let mut rt = start("calendar", 640.0);
    let [start, end] = [samples::day(10, 26), samples::day(11, 4)];
    let value = |rt: &Rt| rt.state.dates.stay.value().clone();
    assert_eq!(value(&rt), samples::range(start, end));
    click(&mut rt, "several");
    assert_eq!(value(&rt), Value::Multiple(vec![start, end]));
    click(&mut rt, "one");
    assert_eq!(value(&rt), Value::Single(Some(start)));
    click(&mut rt, "range");
    assert_eq!(value(&rt), Value::Range(Some(DateRange::new(start, start))));
}

#[test]
fn booked_days_cannot_be_picked_until_the_box_is_cleared() {
    let mut rt = start("calendar", 640.0);
    click(&mut rt, "one");
    rt.update(|_, tx| tx.focus("stay-grid", true));
    settle(&mut rt);
    for key in [Key::Left, Key::Left, Key::Left, Key::Enter] {
        press(&mut rt, key);
    }
    let value = |rt: &Rt| rt.state.dates.stay.value().clone();
    assert_eq!(value(&rt), Value::Single(Some(samples::day(10, 26))));
    click(&mut rt, "booked");
    rt.update(|_, tx| tx.focus("stay-grid", true));
    settle(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(value(&rt), Value::Single(Some(samples::day(10, 23))));
    click(&mut rt, "booked");
    assert_eq!(value(&rt), Value::Single(None));
}

#[test]
fn a_preset_and_the_clear_button_change_the_period() {
    for width in [264.0, 640.0] {
        let mut rt = start("date-picker", width);
        click(&mut rt, "period");
        fits(&rt, "period-popup");
        click(&mut rt, "period-popup-preset-0");
        assert_eq!(*rt.state.dates.period.value(), october(16, 16));
        assert!(!rt.state.dates.period.is_open());
        click(&mut rt, "period-clear");
        assert!(rt.state.dates.period.value().is_empty());
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    }
}

#[test]
fn a_trip_can_be_typed_and_says_why_it_is_refused() {
    let mut rt = start("date-picker", 640.0);
    rt.update(|_, tx| tx.focus("trip", true));
    settle(&mut rt);
    write(&mut rt, "1019202610212026");
    assert_eq!(*rt.state.dates.trip.value(), october(19, 21));
    rt.update(|_, tx| tx.focus("trip", true));
    settle(&mut rt);
    write(&mut rt, "1002");
    rt.update(|_, tx| tx.focus("period", true));
    settle(&mut rt);
    assert!(rt.state.dates.trip.value().is_empty());
    assert!(rt.presented("trip-error").is_some());
}

#[test]
fn alt_and_down_open_the_calendar_of_the_trip() {
    for width in [264.0, 640.0] {
        let mut rt = start("date-picker", width);
        rt.update(|_, tx| tx.focus("trip", true));
        settle(&mut rt);
        let mut down = rune::KeyEvent::from(Key::Down);
        down.mods.alt = true;
        rt.key(down);
        settle(&mut rt);
        assert!(rt.state.dates.trip.is_open());
        fits(&rt, "trip-popup");
    }
}

#[test]
fn the_wheels_skip_noon_and_write_the_time() {
    let mut rt = start("wheel-picker", 264.0);
    rt.update(|_, tx| tx.focus("hour", true));
    settle(&mut rt);
    let hour = |rt: &Rt| rt.state.dates.wheels[0].selected();
    press(&mut rt, Key::Down);
    settle(&mut rt);
    assert_eq!(hour(&rt), Some(10));
    press(&mut rt, Key::Down);
    settle(&mut rt);
    assert_eq!(hour(&rt), Some(0));
    let chosen = rt.state.dates.wheels.each_ref().map(Wheel::selected);
    assert_eq!(samples::pickup_text(chosen), "Pickup at 1:30 AM");
}

#[test]
fn disabling_the_page_closes_the_calendar_and_stops_the_wheels() {
    let mut rt = start("date-picker", 640.0);
    click(&mut rt, "period");
    assert!(rt.state.dates.period.is_open());
    let demo = *DEMOS.iter().find(|(id, _)| *id == "date-picker").unwrap();
    rt.update(move |s, tx| s.configure(demo, false, false, true, 0, tx));
    settle(&mut rt);
    assert!(!rt.state.dates.period.is_open());
    assert!(rt.state.dates.wheels.iter().all(Wheel::is_disabled));
}
