use crate::support::{click, focused, press, rect};
use leno_rune_ui::{
    DatePicker,
    date_picker::{Date, DateRange, Event, Format, Model, Options, Rules, Status, Value},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col, el};

#[expect(clippy::unwrap_used, reason = "the tests name real days")]
fn day(month: u8, day: u8) -> Date {
    Date::new(2026, month, day).unwrap()
}

fn range(from: u8, to: u8) -> Value {
    Value::Range(Some(DateRange::new(day(10, from), day(10, to))))
}

fn one(date: Date) -> Value {
    Value::Single(Some(date))
}

struct Form {
    model: Model,
    rules: Rules<'static>,
    dir: Direction,
    disabled: bool,
    refuse: bool,
    heard: Vec<Value>,
}

impl Form {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let before = self.model.value().clone();
        if self.model.on(event, &Options::new("trip", self.rules), tx) {
            self.heard.push(self.model.value().clone());
            if self.refuse {
                self.model.set_value(before);
            }
        }
    }
}

fn view(s: &Form, _: &mut Cx<Form>) -> El {
    let options = Options::new("trip", s.rules);
    let picker = DatePicker::new(theme(false).with_motion_scale(0.0), "Trip", &options)
        .disabled(s.disabled)
        .clear("Clear the trip")
        .ends("From", "To")
        .build(&s.model, |s: &mut Form| &mut s.model, Form::on);
    leno_rune::overlay::root(
        col()
            .dir(s.dir)
            .w_full()
            .h_full()
            .padding(100.0)
            .child(col().w(300.0).child(picker))
            .child(el().key("after").size(20.0, 20.0).focusable(true)),
    )
}

fn build(value: Value, setup: impl FnOnce(&mut Form)) -> Runtime<Form> {
    let rules = Rules::new(day(10, 16));
    let model = Model::new(value, &Options::new("trip", rules));
    let mut form = Form {
        model: model.typed(&Format::date()),
        rules,
        dir: Direction::Ltr,
        disabled: false,
        refuse: false,
        heard: Vec::new(),
    };
    setup(&mut form);
    let mut rt = Runtime::new(form, view, (1000.0, 900.0), Env::default());
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<Form>) {
    rt.frame(0.0);
    rt.frame(0.0);
}

fn tap(rt: &mut Runtime<Form>, key: &str) {
    click(rt, key);
    settle(rt);
}

fn key(rt: &mut Runtime<Form>, key: Key) {
    press(rt, key);
    settle(rt);
}

fn write(rt: &mut Runtime<Form>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

fn paste(rt: &mut Runtime<Form>, text: &str) {
    rt.paste(text);
    settle(rt);
}

fn focus(rt: &mut Runtime<Form>, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, true));
    settle(rt);
}

fn heard(rt: &mut Runtime<Form>) -> Vec<Value> {
    std::mem::take(&mut rt.state.heard)
}

fn value(rt: &Runtime<Form>) -> Value {
    rt.state.model.value().clone()
}

fn month(rt: &mut Runtime<Form>) -> String {
    rt.state.model.calendar().month().to_string()
}

fn alt_down(rt: &mut Runtime<Form>) {
    let mut event = KeyEvent::from(Key::Down);
    event.mods = Mods {
        alt: true,
        ..Mods::default()
    };
    rt.key(event);
    settle(rt);
}

fn tree(rt: &Runtime<Form>) -> String {
    format!("{:?}", rt.accessibility_tree())
}

#[test]
fn a_typed_date_moves_the_calendar() {
    let mut rt = build(Value::Single(None), |_| {});
    focus(&mut rt, "trip");
    write(&mut rt, "1225202");
    assert_eq!(heard(&mut rt), [], "nothing until the date is whole");
    write(&mut rt, "6");
    assert_eq!(heard(&mut rt), [one(day(12, 25))]);

    alt_down(&mut rt);
    assert!(rt.state.model.is_open());
    assert_eq!(month(&mut rt), "2026-12");
    assert_eq!(focused(&rt), "trip-calendar-grid");
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Enter);
    assert!(!rt.state.model.is_open());
    assert_eq!(value(&rt), one(day(12, 26)));

    // Focus is back in the part it came from, and the field follows.
    assert_eq!(focused(&rt), "trip-year");
    focus(&mut rt, "trip-day");
    key(&mut rt, Key::Down);
    assert_eq!(value(&rt), one(day(12, 25)));
}

#[test]
fn a_picked_day_fills_the_field() {
    let mut rt = build(Value::Single(None), |_| {});
    tap(&mut rt, "trip-open");
    assert!(rt.state.model.is_open());
    tap(&mut rt, "trip-calendar-day-2026-10-21");
    assert!(!rt.state.model.is_open());
    assert_eq!(heard(&mut rt), [one(day(10, 21))]);
    focus(&mut rt, "trip");
    key(&mut rt, Key::Up);
    assert_eq!(value(&rt), one(day(11, 21)));

    // A press in the field closes the calendar and goes there.
    tap(&mut rt, "trip-open");
    tap(&mut rt, "trip-day");
    assert!(!rt.state.model.is_open());
    assert_eq!(focused(&rt), "trip-day");
    key(&mut rt, Key::Up);
    assert_eq!(value(&rt), one(day(11, 22)));
}

#[test]
fn a_date_that_is_not_allowed_stays_with_its_reason() {
    let mut rt = build(one(day(10, 20)), |form| {
        form.rules.min = Some(day(10, 5));
        form.rules.unavailable = &|date| date == day(11, 20);
    });
    focus(&mut rt, "trip");
    write(&mut rt, "11");
    assert_eq!(heard(&mut rt), [Value::Single(None)], "no bad date");
    assert!(!tree(&rt).contains("not available"), "not while typing");
    focus(&mut rt, "after");
    let all = tree(&rt);
    assert!(all.contains("This date is not available."), "{all}");
    assert!(all.contains("November"), "{all}");

    // The calendar opens where the date is, so that another is close.
    tap(&mut rt, "trip-open");
    assert_eq!(month(&mut rt), "2026-11");
    key(&mut rt, Key::Escape);
    assert!(tree(&rt).contains("November"));

    focus(&mut rt, "trip-month");
    write(&mut rt, "10");
    assert_eq!(heard(&mut rt), [one(day(10, 20))]);
    write(&mut rt, "01");
    focus(&mut rt, "after");
    assert!(tree(&rt).contains("Enter 10/05/2026 or later."));
    assert_eq!(value(&rt), Value::Single(None));

    // A form that is reset shows its value again.
    rt.update(|form, _| form.model.set_value(Value::Single(None)));
    settle(&mut rt);
    let all = tree(&rt);
    assert!(
        !all.contains("or later") && !all.contains("October"),
        "{all}"
    );
}

#[test]
fn a_range_is_typed_pasted_and_picked() {
    let mut rt = build(Value::Range(None), |_| {});
    focus(&mut rt, "trip-start");
    write(&mut rt, "10102026");
    assert_eq!(heard(&mut rt), []);
    write(&mut rt, "10122026");
    assert_eq!(heard(&mut rt), [range(10, 12)]);

    paste(&mut rt, "Oct 20 \u{2013} Oct 22, 2026");
    assert_eq!(value(&rt), range(20, 22));
    paste(&mut rt, "sometime");
    assert_eq!(value(&rt), range(20, 22));
    assert!(tree(&rt).contains("The pasted text is not a date."));

    tap(&mut rt, "trip-open");
    tap(&mut rt, "trip-calendar-day-2026-10-05");
    tap(&mut rt, "trip-calendar-day-2026-10-07");
    assert_eq!(value(&rt), range(5, 7));
    let all = tree(&rt);
    assert!(!all.contains("pasted text"), "{all}");
    assert!(all.contains("From") && all.contains("To"), "{all}");
}

#[test]
fn a_range_says_what_is_wrong_with_it_as_a_whole() {
    let mut rt = build(Value::Range(None), |form| {
        form.rules.min_days = 3;
        form.rules.max_days = Some(7);
        form.rules.unavailable = &|date| date == day(10, 15);
    });
    for (text, error) in [
        ("10/05/2026 - 10/06/2026", "Choose at least 3 days."),
        ("10/05/2026 - 10/14/2026", "Choose at most 7 days."),
        (
            "10/12/2026 - 10/17/2026",
            "Some of these dates are not available.",
        ),
        ("10/07/2026 - 10/05/2026", "Enter 10/07/2026 or later."),
    ] {
        focus(&mut rt, "trip-start-month");
        paste(&mut rt, text);
        assert!(!tree(&rt).contains(error), "{text} while typing");
        focus(&mut rt, "after");
        assert!(tree(&rt).contains(error), "{text}: {}", tree(&rt));
        assert_eq!(value(&rt), Value::Range(None));
    }
    tap(&mut rt, "trip-clear");
    write(&mut rt, "10052026");
    focus(&mut rt, "after");
    assert!(tree(&rt).contains("Enter both dates."));
}

#[test]
fn the_app_may_refuse_and_change_the_value() {
    let mut rt = build(one(day(10, 20)), |form| form.refuse = true);
    focus(&mut rt, "trip");
    write(&mut rt, "12");
    assert_eq!(heard(&mut rt), [one(day(12, 20))]);
    let all = tree(&rt);
    assert!(all.contains("October") && !all.contains("December"));

    rt.update(|form, _| {
        form.model.set_value(one(day(3, 4)));
        form.refuse = false;
    });
    settle(&mut rt);
    assert!(tree(&rt).contains("March"));
    tap(&mut rt, "trip-clear");
    assert_eq!(heard(&mut rt), [Value::Single(None)]);
    assert_eq!(focused(&rt), "trip-month");
}

#[test]
fn a_disabled_field_takes_nothing_and_a_read_only_one_opens() {
    let mut rt = build(one(day(10, 20)), |form| {
        form.rules.status = Status::ReadOnly;
    });
    focus(&mut rt, "trip");
    write(&mut rt, "12");
    alt_down(&mut rt);
    assert!(rt.state.model.is_open());
    tap(&mut rt, "trip-calendar-day-2026-10-21");
    assert_eq!(heard(&mut rt), []);
    assert!(rt.presented("trip-clear").is_none());
    rt.update(|form, tx| {
        form.disabled = true;
        form.model.close(tx);
    });
    settle(&mut rt);
    tap(&mut rt, "trip-open");
    assert!(!rt.state.model.is_open());
}

#[test]
fn the_calendar_hangs_from_the_box_in_both_directions() {
    let mut rt = build(one(day(10, 20)), |_| {});
    let [left, top, width, height] = rect(&rt, "trip-field");
    let button = rect(&rt, "trip-open");
    assert!(left + width - button[0] - button[2] < 6.0);
    tap(&mut rt, "trip-open");
    assert_eq!(rect(&rt, "trip-calendar")[1], top + height + 4.0);

    let mut rt = build(one(day(10, 20)), |form| form.dir = Direction::Rtl);
    settle(&mut rt);
    let [left, _, width, _] = rect(&rt, "trip-field");
    assert!(rect(&rt, "trip-open")[0] - left < 6.0);
    let year = rect(&rt, "trip-year");
    assert!(left + width - year[0] - year[2] < 20.0);
}

#[test]
fn several_dates_keep_the_button() {
    let mut rt = build(Value::Multiple(vec![day(10, 5)]), |_| {});
    assert!(rt.presented("trip-open").is_none());
    tap(&mut rt, "trip");
    assert!(rt.state.model.is_open());
}
