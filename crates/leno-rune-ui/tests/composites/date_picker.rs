use crate::support::{click, close, focused, node, press, rect, space};
use leno_rune_ui::{
    DatePicker,
    date_picker::{Calendar, Date, DateRange, Event, Model, Options, Preset, Rules, Status, Value},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Runtime, Tx, col, el};

#[expect(clippy::unwrap_used, reason = "the tests name days of October")]
fn october(day: u8) -> Date {
    Date::new(2026, 10, day).unwrap()
}

fn range(from: u8, to: u8) -> Value {
    Value::Range(Some(DateRange::new(october(from), october(to))))
}

struct Form {
    model: Model,
    rules: Rules<'static>,
    error: &'static str,
    dir: Direction,
    disabled: bool,
    refuse: bool,
    shown: bool,
    /// More presets, and the room around the field.
    more: usize,
    pad: f32,
    changes: usize,
}

impl Form {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let before = self.model.value().clone();
        if self.model.on(event, &Options::new("due", self.rules), tx) {
            self.changes += 1;
            if self.refuse {
                self.model.set_value(before);
            }
        }
    }
}

fn numbered(calendar: Calendar<'_>) -> Calendar<'_> {
    calendar.week_numbers(true)
}

fn view(s: &Form, _: &mut Cx<Form>) -> El {
    let options = Options::new("due", s.rules);
    let today = match s.model.value() {
        Value::Single(_) => Value::Single(Some(october(16))),
        Value::Multiple(_) => Value::Multiple(vec![october(16)]),
        Value::Range(_) => range(16, 16),
    };
    let presets = [
        Preset::new("Today", today),
        Preset::new("Last 7 days", range(10, 16)),
    ];
    let more = (0..s.more).map(|_| Preset::new("Since last month", range(1, 16)));
    let picker = DatePicker::new(theme(false).with_motion_scale(0.0), "Due date", &options)
        .description("When it has to be done.")
        .error(s.error)
        .required(true)
        .disabled(s.disabled)
        .presets(presets.into_iter().chain(more))
        .calendar(&numbered)
        .clear("Clear the date")
        .build(&s.model, |s: &mut Form| &mut s.model, Form::on);
    let field = col().w(280.0).children(s.shown.then_some(picker));
    leno_rune::overlay::root(
        col()
            .dir(s.dir)
            .w_full()
            .h_full()
            .padding(s.pad)
            .child(field)
            .child(el().key("after").size(20.0, 20.0).focusable(true)),
    )
}

fn build(value: Value, setup: impl FnOnce(&mut Form)) -> Runtime<Form> {
    let rules = Rules::new(october(16));
    let mut form = Form {
        model: Model::new(value, &Options::new("due", rules)),
        rules,
        error: "",
        dir: Direction::Ltr,
        disabled: false,
        refuse: false,
        shown: true,
        more: 0,
        pad: 200.0,
        changes: 0,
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

fn day(date: &str) -> String {
    format!("due-calendar-day-{date}")
}

fn tap(rt: &mut Runtime<Form>, key: &str) {
    click(rt, key);
    settle(rt);
}

fn key(rt: &mut Runtime<Form>, key: Key) {
    press(rt, key);
    settle(rt);
}

fn is_open(rt: &Runtime<Form>) -> bool {
    rt.state.model.is_open()
}

fn value(rt: &Runtime<Form>) -> &Value {
    rt.state.model.value()
}

#[test]
fn the_keyboard_opens_picks_and_returns() {
    let mut rt = build(Value::Single(None), |_| {});
    key(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "due");
    key(&mut rt, Key::Enter);
    assert_eq!(focused(&rt), "due-calendar-grid");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(*value(&rt), Value::Single(Some(october(23))));
    assert!(!is_open(&rt));
    assert_eq!(focused(&rt), "due");

    // The selected day closes too, and stays.
    key(&mut rt, space());
    assert!(is_open(&rt));
    key(&mut rt, Key::Enter);
    assert!(!is_open(&rt));
    assert_eq!(*value(&rt), Value::Single(Some(october(23))));
    assert_eq!(rt.state.changes, 1);
}

#[test]
fn a_range_closes_after_its_end_and_escape_leaves_the_value() {
    let mut rt = build(range(2, 4), |_| {});
    tap(&mut rt, "due");
    tap(&mut rt, &day("2026-10-10"));
    key(&mut rt, Key::Escape);
    assert!(is_open(&rt), "only the start is given up");
    key(&mut rt, Key::Escape);
    assert!(!is_open(&rt));
    assert_eq!(focused(&rt), "due");
    assert_eq!(*value(&rt), range(2, 4));

    tap(&mut rt, "due");
    tap(&mut rt, &day("2026-10-10"));
    tap(&mut rt, "due");
    assert!(!is_open(&rt));
    tap(&mut rt, "due");
    tap(&mut rt, &day("2026-10-12"));
    assert!(is_open(&rt), "it starts over each time it opens");
    tap(&mut rt, &day("2026-10-14"));
    assert!(!is_open(&rt));
    assert_eq!(*value(&rt), range(12, 14));
}

#[test]
fn presets_pick_at_once_if_the_rules_allow_them() {
    let mut rt = build(Value::Range(None), |_| {});
    tap(&mut rt, "due");
    tap(&mut rt, "due-popup-preset-1");
    assert_eq!(*value(&rt), range(10, 16));
    assert!(!is_open(&rt));
    assert_eq!(focused(&rt), "due");

    rt.update(|form, _| form.rules.min = Some(october(12)));
    rt.frame(0.0);
    tap(&mut rt, "due");
    tap(&mut rt, "due-popup-preset-1");
    tap(&mut rt, &day("2026-10-09"));
    assert!(is_open(&rt), "what the rules forbid does nothing");
    tap(&mut rt, "due-popup-preset-0");
    assert_eq!(*value(&rt), range(16, 16));
}

#[test]
fn the_clear_button_empties_the_field_and_hands_over_focus() {
    let mut rt = build(Value::Single(Some(october(20))), |_| {});
    tap(&mut rt, "due-clear");
    assert_eq!(*value(&rt), Value::Single(None));
    assert_eq!(focused(&rt), "due");
    assert!(!is_open(&rt));
    rt.frame(1.0);
    assert!(rt.presented("due-clear").is_none());
}

#[test]
fn it_names_its_value_and_its_problem() {
    let mut rt = build(Value::Single(None), |_| {});
    let trigger = node(&rt, "due");
    assert_eq!(trigger.label(), Some("Due date, Pick a date"));
    assert!(trigger.is_required());
    rt.update(|form, _| {
        form.model.set_value(Value::Single(Some(october(20))));
        form.error = "Too late.";
    });
    settle(&mut rt);
    let trigger = node(&rt, "due");
    assert_eq!(trigger.label(), Some("Due date, Oct 20, 2026"));
    assert!(trigger.invalid().is_some());
    assert!(rt.presented("due-error").is_some());
    tap(&mut rt, "due-label");
    assert_eq!(focused(&rt), "due");
}

#[test]
fn a_disabled_field_stays_shut_and_a_read_only_one_only_shows() {
    let mut rt = build(Value::Single(Some(october(20))), |form| {
        form.rules.status = Status::ReadOnly;
    });
    assert!(rt.presented("due-clear").is_none());
    tap(&mut rt, "due");
    tap(&mut rt, &day("2026-10-21"));
    assert!(is_open(&rt));
    assert_eq!(*value(&rt), Value::Single(Some(october(20))));

    rt.update(|form, tx| {
        form.disabled = true;
        form.model.close(tx);
    });
    settle(&mut rt);
    assert!(rt.presented("due-calendar").is_none());
    tap(&mut rt, "due");
    assert!(!is_open(&rt));
    assert_eq!(rt.state.changes, 0);
}

#[test]
fn the_app_may_refuse_or_take_the_field_away() {
    let mut rt = build(Value::Single(None), |form| form.refuse = true);
    tap(&mut rt, "due");
    tap(&mut rt, &day("2026-10-21"));
    assert_eq!(*value(&rt), Value::Single(None));
    assert!(!is_open(&rt));

    tap(&mut rt, "due");
    rt.update(|form, _| form.shown = false);
    settle(&mut rt);
    assert!(rt.presented("due-calendar").is_none());
    key(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "after");
}

#[test]
fn the_calendar_hangs_from_the_start_of_the_field() {
    let mut rt = build(Value::Single(Some(october(20))), |_| {});
    let field = rect(&rt, "due-box");
    tap(&mut rt, "due");
    let calendar = rect(&rt, "due-calendar");
    let presets = rect(&rt, "due-popup-preset-0");
    assert_eq!(calendar[1], field[1] + field[3] + 4.0);
    assert!(presets[0] > field[0] && presets[0] + presets[2] < calendar[0]);

    let mut rt = build(Value::Single(None), |form| form.dir = Direction::Rtl);
    let field = rect(&rt, "due-box");
    tap(&mut rt, "due");
    let presets = rect(&rt, "due-popup-preset-0");
    let calendar = rect(&rt, "due-calendar");
    assert!(presets[0] + presets[2] < field[0] + field[2]);
    assert!(presets[0] > calendar[0] + calendar[2]);
}

#[test]
fn presets_wrap_above_the_calendar_in_a_narrow_window() {
    for dir in [Direction::Ltr, Direction::Rtl] {
        let mut rt = build(Value::Range(None), |form| {
            form.dir = dir;
            form.more = 2;
            form.pad = 20.0;
        });
        rt.set_viewport((320.0, 900.0), 1.0);
        settle(&mut rt);
        tap(&mut rt, "due");
        let calendar = rect(&rt, "due-calendar");
        assert!(calendar[0] >= 0.0 && calendar[0] + calendar[2] <= 320.0);
        let presets = [0, 1, 2, 3].map(|at| rect(&rt, &format!("due-popup-preset-{at}")));
        for [x, y, w, h] in presets {
            assert!(y + h < calendar[1]);
            assert!(x >= calendar[0] && x + w <= calendar[0] + calendar[2]);
        }
        let [first, second, .., last] = presets;
        assert!(close(first[1], second[1]));
        assert_eq!(first[0] > second[0], dir == Direction::Rtl);
        assert!(last[1] >= first[1] + first[3], "it wraps");
        tap(&mut rt, "due-popup-preset-3");
        assert_eq!(*value(&rt), range(1, 16));

        rt.set_viewport((1000.0, 900.0), 1.0);
        settle(&mut rt);
        tap(&mut rt, "due");
        let (calendar, last) = (rect(&rt, "due-calendar"), rect(&rt, "due-popup-preset-3"));
        assert!(last[1] > calendar[1], "beside it with more room");
    }
}

#[test]
fn several_dates_keep_it_open() {
    let mut rt = build(Value::Multiple(vec![]), |_| {});
    tap(&mut rt, "due");
    tap(&mut rt, &day("2026-10-21"));
    tap(&mut rt, &day("2026-10-05"));
    assert!(is_open(&rt));
    assert_eq!(*value(&rt), Value::Multiple(vec![october(5), october(21)]));
}
