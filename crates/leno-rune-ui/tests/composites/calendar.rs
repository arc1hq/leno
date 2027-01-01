use crate::support::{center, chord, click, focused, held, node, point, press, rect, space};
use leno_rune_ui::{
    Calendar,
    calendar::{
        Date, DateRange, Day, Event, Model, Month, Options, Rules, Status, Value, Weekday, Weeks,
        note,
    },
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Mods, PhysicalKeyCode, Runtime, Tx, el, row};

#[expect(clippy::unwrap_used, reason = "the tests name days of October")]
fn october(day: u8) -> Date {
    Date::new(2026, 10, day).unwrap()
}

fn range(from: u8, to: u8) -> Value {
    Value::Range(Some(DateRange::new(october(from), october(to))))
}

struct Trip {
    model: Model,
    taken: Vec<Date>,
    rules: Rules<'static>,
    dir: Direction,
    refuse: bool,
    selects: bool,
    prices: bool,
    changes: usize,
}

impl Trip {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let before = self.model.value().clone();
        let taken = |date| self.taken.contains(&date);
        let rules = Rules {
            unavailable: &taken,
            ..self.rules
        };
        if self.model.on(event, &Options::new("trip", rules), tx) {
            self.changes += 1;
            if self.refuse {
                self.model.set_value(before);
            }
        }
    }
}

fn view(s: &Trip, _: &mut Cx<Trip>) -> El {
    let taken = |date| s.taken.contains(&date);
    let rules = Rules {
        unavailable: &taken,
        ..s.rules
    };
    let options = Options::new("trip", rules);
    let price = |day: &Day| (!day.outside).then(|| note(&theme(false), day, "$9"));
    let describe = |_: &Day| Some("9 dollars".to_owned());
    let calendar = Calendar::new(theme(false).with_motion_scale(0.0), "Trip", &options)
        .month_select(s.selects)
        .week_numbers(s.selects);
    let calendar = if s.prices {
        calendar.slot(&price).describe(&describe)
    } else {
        calendar
    };
    let calendar = calendar.build(&s.model, Trip::on);
    leno_rune::overlay::root(
        row()
            .dir(s.dir)
            .items_start()
            .child(el().key("before").size(20.0, 20.0).focusable(true))
            .child(calendar),
    )
}

fn build(value: Value, setup: impl FnOnce(&mut Trip)) -> Runtime<Trip> {
    let rules = Rules::new(october(16));
    let mut trip = Trip {
        model: Model::new(value, &rules),
        taken: Vec::new(),
        rules,
        dir: Direction::Ltr,
        refuse: false,
        selects: false,
        prices: false,
        changes: 0,
    };
    setup(&mut trip);
    let mut rt = Runtime::new(trip, view, (800.0, 600.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn day(date: &str) -> String {
    format!("trip-day-{date}")
}

fn value(rt: &Runtime<Trip>) -> &Value {
    rt.state.model.value()
}

fn month(rt: &Runtime<Trip>) -> String {
    rt.state.model.month().to_string()
}

fn focus(rt: &mut Runtime<Trip>) {
    rt.update(|_, tx| tx.focus("trip-grid", true));
    rt.frame(0.0);
}

fn said(rt: &mut Runtime<Trip>) -> String {
    let words = rt.take_announcements().into_iter();
    words.map(|(text, _)| text).collect::<Vec<_>>().join("; ")
}

#[test]
fn a_press_picks_a_day_and_the_app_may_refuse() {
    let mut rt = build(Value::Single(None), |_| {});
    click(&mut rt, &day("2026-10-20"));
    assert_eq!(*value(&rt), Value::Single(Some(october(20))));
    assert_eq!(focused(&rt), "trip-grid");
    let cell = node(&rt, &day("2026-10-20"));
    assert_eq!(cell.label(), Some("Tuesday, October 20, 2026"));
    assert_eq!(cell.is_selected(), Some(true));
    rt.state.refuse = true;
    click(&mut rt, &day("2026-10-21"));
    assert_eq!(rt.state.changes, 2);
    assert_eq!(*value(&rt), Value::Single(Some(october(20))));
}

#[test]
fn the_keyboard_reaches_every_day_from_one_tab_stop() {
    let mut rt = build(Value::Single(None), |_| {});
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    for stop in ["trip-previous", "trip-next", "trip-grid"] {
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt), stop);
    }
    for key in [Key::Right, Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(*value(&rt), Value::Single(Some(october(24))));
    press(&mut rt, Key::Home);
    press(&mut rt, space());
    assert_eq!(*value(&rt), Value::Single(Some(october(18))));
    said(&mut rt);
    press(&mut rt, Key::PageDown);
    assert_eq!(month(&rt), "2026-11");
    assert_eq!(said(&mut rt), "November 2026");
    assert_eq!(focused(&rt), "trip-grid", "the month turned under it");
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    chord(&mut rt, Key::PageUp, shift);
    assert_eq!(month(&rt), "2025-11");
    let changes = rt.state.changes;
    held(&mut rt, PhysicalKeyCode::Enter, Key::Enter);
    assert_eq!(rt.state.changes, changes);
}

#[test]
fn the_buttons_turn_the_months_and_stop_at_the_ends() {
    let mut rt = build(Value::Single(None), |trip| {
        trip.rules.max = Date::new(2026, 11, 10);
    });
    let before = rect(&rt, "trip-grid");
    rt.update(|_, tx| tx.focus("trip-next", true));
    rt.frame(0.0);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Enter);
    assert_eq!(month(&rt), "2026-11");
    assert_eq!(focused(&rt), "trip-next");
    assert!(node(&rt, "trip-next").is_disabled());
    assert_eq!(rect(&rt, "trip-grid"), before, "the layout does not jump");
    click(&mut rt, "trip-previous");
    click(&mut rt, "trip-previous");
    assert_eq!(month(&rt), "2026-09");
}

#[test]
fn a_range_previews_under_the_pointer_and_escape_gives_it_up() {
    let mut rt = build(range(2, 4), |_| {});
    click(&mut rt, &day("2026-10-10"));
    assert_eq!(*value(&rt), range(2, 4), "a start alone is no value");
    assert_eq!(said(&mut rt), "Oct 10, 2026, start of range");
    let at = center(&rt, &day("2026-10-13"));
    point(&mut rt, at);
    let end = node(&rt, &day("2026-10-13"));
    assert_eq!(end.label(), Some("Tuesday, October 13, 2026, end of range"));
    point(&mut rt, (790.0, 590.0));
    assert_eq!(
        node(&rt, &day("2026-10-13")).label(),
        Some("Tuesday, October 13, 2026")
    );
    press(&mut rt, Key::Escape);
    let end = node(&rt, &day("2026-10-04"));
    assert_eq!(end.label(), Some("Sunday, October 4, 2026, end of range"));
    click(&mut rt, &day("2026-10-14"));
    click(&mut rt, &day("2026-10-10"));
    assert_eq!(*value(&rt), range(10, 14), "in either order");
    assert!(said(&mut rt).ends_with("Oct 10, 2026 \u{2013} Oct 14, 2026"));
}

#[test]
fn days_that_cannot_be_picked_say_so() {
    let mut rt = build(Value::Single(None), |trip| {
        trip.taken = vec![october(17)];
        trip.rules.min = Some(october(5));
    });
    click(&mut rt, &day("2026-10-02"));
    click(&mut rt, &day("2026-10-17"));
    press(&mut rt, Key::Enter);
    assert_eq!(*value(&rt), Value::Single(None));
    let taken = node(&rt, &day("2026-10-17"));
    assert!(taken.is_disabled());
    assert_eq!(
        taken.label(),
        Some("Saturday, October 17, 2026, unavailable")
    );

    // A day that is taken while a range from it waits for its end.
    rt.state.taken.clear();
    rt.state.model.set_value(Value::Range(None));
    rt.frame(0.0);
    click(&mut rt, &day("2026-10-20"));
    rt.state.taken = vec![october(20)];
    rt.update(|_, _| {});
    rt.frame(0.0);
    click(&mut rt, &day("2026-10-22"));
    assert_eq!(*value(&rt), Value::Range(None));
}

#[test]
fn a_disabled_calendar_ignores_people_and_a_read_only_one_lets_them_look() {
    let mut rt = build(Value::Single(Some(october(20))), |trip| {
        trip.rules.status = Status::ReadOnly;
    });
    click(&mut rt, &day("2026-10-21"));
    click(&mut rt, "trip-next");
    assert_eq!(month(&rt), "2026-11");
    focus(&mut rt);
    press(&mut rt, Key::PageUp);
    press(&mut rt, Key::Enter);
    assert_eq!(month(&rt), "2026-10");
    assert_eq!(rt.state.changes, 0);

    rt.update(|trip, _| trip.rules.status = Status::Disabled);
    rt.frame(0.0);
    assert_ne!(focused(&rt), "trip-grid");
    click(&mut rt, "trip-next");
    click(&mut rt, &day("2026-10-21"));
    assert_eq!(month(&rt), "2026-10");
    assert_eq!(rt.state.changes, 0);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    assert_ne!(focused(&rt), "trip-grid");
}

#[test]
fn several_days_toggle_up_to_the_limit() {
    let mut rt = build(Value::Multiple(vec![]), |trip| trip.rules.limit = Some(2));
    assert!(node(&rt, "trip-grid").is_multiselectable());
    for at in ["2026-10-12", "2026-10-05", "2026-10-20", "2026-10-12"] {
        click(&mut rt, &day(at));
    }
    assert_eq!(*value(&rt), Value::Multiple(vec![october(5)]));
}

#[test]
fn months_stand_side_by_side_and_mirror() {
    let months = |trip: &mut Trip| {
        trip.rules.months = 2;
        trip.rules.first_weekday = Weekday::Monday;
        trip.rules.weeks = Weeks::Six;
    };
    let rt = build(Value::Single(None), months);
    let [x, _, w, h] = rect(&rt, "trip-2026-10");
    let second = rect(&rt, "trip-2026-11");
    assert_eq!(second[0] - x - w, 16.0);
    assert_eq!(second[3], h);
    // 5 October 2026 is a Monday.
    assert_eq!(rect(&rt, &day("2026-10-05"))[0], x);

    let mut rt = build(Value::Single(None), |trip| {
        months(trip);
        trip.dir = Direction::Rtl;
    });
    let [x, _, w, _] = rect(&rt, "trip-2026-10");
    assert!(x > rect(&rt, "trip-2026-11")[0]);
    let monday = rect(&rt, &day("2026-10-05"));
    assert_eq!(monday[0] + monday[2], x + w);
    assert!(rect(&rt, "trip-previous")[0] > rect(&rt, "trip-next")[0]);
    focus(&mut rt);
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Enter);
    assert_eq!(*value(&rt), Value::Single(Some(october(17))));
}

#[test]
fn the_heading_chooses_a_month_and_a_year() {
    let mut rt = build(Value::Single(None), |trip| trip.selects = true);
    click(&mut rt, "trip-month");
    click(&mut rt, "trip-month-option-2");
    assert_eq!(month(&rt), "2026-03");
    assert_eq!(said(&mut rt), "March 2026");
    click(&mut rt, "trip-year");
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Enter);
    assert_eq!(month(&rt), "2025-03");
    assert_eq!(focused(&rt), "trip-year");
}

#[test]
fn a_slot_makes_every_day_taller_and_is_described() {
    let plain = build(Value::Single(None), |_| {});
    let key = day("2026-10-16");
    assert_eq!(rect(&plain, &key)[2..], [32.0, 32.0]);
    let rt = build(Value::Single(None), |trip| trip.prices = true);
    assert_eq!(rect(&rt, &key)[2..], [32.0, 46.0]);
    assert_eq!(node(&rt, &key).description(), Some("9 dollars"));
}

#[test]
fn the_app_shows_a_month_and_reveals_a_day() {
    let mut rt = build(Value::Single(None), |_| {});
    rt.update(|trip, _| trip.model.show(Month::new(2027, 2).unwrap()));
    rt.frame(0.0);
    assert_eq!(month(&rt), "2027-02");
    let date = Date::new(2026, 12, 24).unwrap();
    rt.update(|trip, _| trip.model.reveal(date, &trip.rules));
    rt.frame(0.0);
    focus(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(*value(&rt), Value::Single(Some(date)));
}

#[test]
fn every_month_side_by_side_has_its_own_lists() {
    let mut rt = build(Value::Single(None), |trip| {
        trip.selects = true;
        trip.rules.months = 2;
    });
    click(&mut rt, "trip-month-1");
    click(&mut rt, "trip-month-1-option-9");
    assert_eq!(month(&rt), "2026-09", "October is the second month");
    click(&mut rt, "trip-year-1");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(month(&rt), "2027-09");
    assert_eq!(focused(&rt), "trip-year-1");
    click(&mut rt, "trip-month");
    click(&mut rt, "trip-month-option-7");
    assert_eq!(month(&rt), "2027-08");
}
