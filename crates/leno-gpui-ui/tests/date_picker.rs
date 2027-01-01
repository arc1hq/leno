#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Focusable, KeyUpEvent, Keystroke, Modifiers, Pixels, Render,
    TestAppContext, VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    DatePicker,
    date_picker::{Date, DateRange, Model, Preset, Rules, Status, Value},
    theme,
};

fn october(day: u8) -> Date {
    Date::new(2026, 10, day).unwrap()
}

fn range(from: u8, to: u8) -> Value {
    Value::Range(Some(DateRange::new(october(from), october(to))))
}

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Form {
    model: Model,
    value: Value,
    rules: Rules<'static>,
    error: &'static str,
    disabled: bool,
    refuse: bool,
    rtl: bool,
    shown: bool,
    /// More presets, and the room around the field.
    more: usize,
    pad: f32,
    asked: usize,
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let week = DateRange::new(october(10), october(16));
        let today = match self.value {
            Value::Single(_) => Value::Single(Some(october(16))),
            Value::Multiple(_) => Value::Multiple(vec![october(16)]),
            Value::Range(_) => range(16, 16),
        };
        let presets = [
            Preset::new("Today", today),
            Preset::new("Last 7 days", Value::Range(Some(week))),
        ];
        let more = (0..self.more).map(|_| Preset::new("Since last month", range(1, 16)));
        let picker = DatePicker::new(
            theme(false).with_motion_scale(0.),
            "due",
            "Due date",
            self.rules,
        )
        .description("When it has to be done.")
        .error(self.error)
        .required(true)
        .disabled(self.disabled)
        .rtl(self.rtl)
        .presets(presets.into_iter().chain(more))
        .calendar(|calendar| calendar.week_numbers(true))
        .clear("Clear the date")
        .build(
            &self.model.clone(),
            &self.value.clone(),
            cx.listener(|view, value: &Value, _, cx| {
                view.asked += 1;
                if !view.refuse {
                    view.value = value.clone();
                }
                cx.notify();
            }),
            window,
            cx,
        );
        let field = div().w(px(280.)).children(self.shown.then_some(picker));
        div().size_full().p(px(self.pad)).child(field)
    }
}

type View = Entity<Form>;

fn open(cx: &mut TestAppContext, value: Value) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Form {
        model: Model::new("due", cx),
        value,
        rules: Rules::new(october(16)),
        error: "",
        disabled: false,
        refuse: false,
        rtl: false,
        shown: true,
        more: 0,
        pad: 200.,
        asked: 0,
    });
    cx.simulate_resize(size(px(1000.), px(900.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Form)) {
    view.update(cx, |view, cx| {
        change(view);
        cx.notify();
    });
    cx.run_until_parked();
}

fn rect(cx: &mut VisualTestContext, key: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(key)
}

fn click(cx: &mut VisualTestContext, key: &'static str) {
    let at = rect(cx, key).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

fn is_open(view: &View, cx: &VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.model.is_open())
}

fn has_focus(view: &View, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).is_focused(window))
}

fn value(view: &View, cx: &VisualTestContext) -> Value {
    view.read_with(cx, |view, _| view.value.clone())
}

fn heard(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap()
}

#[gpui::test]
fn the_keyboard_opens_picks_and_returns(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    focus(&view, cx);
    press(cx, "enter");
    assert!(is_open(&view, cx));
    assert!(!has_focus(&view, cx), "the days have focus");
    press(cx, "down");
    press(cx, "enter");
    assert_eq!(value(&view, cx), Value::Single(Some(october(23))));
    assert!(!is_open(&view, cx) && has_focus(&view, cx));

    // The selected day closes too, and stays.
    press(cx, "space");
    press(cx, "enter");
    assert!(!is_open(&view, cx));
    assert_eq!(value(&view, cx), Value::Single(Some(october(23))));
    assert_eq!(view.read_with(cx, |view, _| view.asked), 1);
}

#[gpui::test]
fn a_range_closes_after_its_end_and_escape_leaves_the_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, range(2, 4));
    click(cx, "due");
    click(cx, "due-calendar:2026-10-10");
    assert!(is_open(&view, cx));
    press(cx, "escape");
    assert!(is_open(&view, cx), "only the start is given up");
    press(cx, "escape");
    assert!(!is_open(&view, cx) && has_focus(&view, cx));
    assert_eq!(value(&view, cx), range(2, 4));

    click(cx, "due");
    click(cx, "due-calendar:2026-10-10");
    click(cx, "due");
    assert!(!is_open(&view, cx));
    click(cx, "due");
    click(cx, "due-calendar:2026-10-12");
    assert!(is_open(&view, cx), "it starts over each time it opens");
    click(cx, "due-calendar:2026-10-14");
    assert!(!is_open(&view, cx));
    assert_eq!(value(&view, cx), range(12, 14));
}

#[gpui::test]
fn presets_pick_at_once_if_the_rules_allow_them(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Range(None));
    click(cx, "due");
    click(cx, "due-popup-preset-1");
    assert_eq!(value(&view, cx), range(10, 16));
    assert!(!is_open(&view, cx) && has_focus(&view, cx));

    set(&view, cx, |view| view.rules.min = Some(october(12)));
    click(cx, "due");
    click(cx, "due-popup-preset-1");
    click(cx, "due-calendar:2026-10-09");
    assert!(is_open(&view, cx), "what the rules forbid does nothing");
    click(cx, "due-popup-preset-0");
    assert_eq!(value(&view, cx), range(16, 16));
}

#[gpui::test]
fn the_clear_button_empties_the_field_and_hands_over_focus(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(Some(october(20))));
    click(cx, "due-clear");
    assert_eq!(value(&view, cx), Value::Single(None));
    assert!(has_focus(&view, cx) && !is_open(&view, cx));
    assert!(rect(cx, "due-clear").is_none());
}

#[gpui::test]
fn it_names_its_value_and_its_problem(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    let tree = heard(cx);
    assert!(tree.contains("Due date, Pick a date"), "{tree}");
    assert!(tree.contains("When it has to be done."), "{tree}");
    set(&view, cx, |view| {
        view.value = Value::Single(Some(october(20)));
        view.error = "Too late.";
    });
    let tree = heard(cx);
    assert!(tree.contains("Due date, Oct 20, 2026"), "{tree}");
    assert!(tree.contains("Too late."), "{tree}");
}

#[gpui::test]
fn a_disabled_field_stays_shut_and_a_read_only_one_only_shows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(Some(october(20))));
    set(&view, cx, |view| view.rules.status = Status::ReadOnly);
    assert!(rect(cx, "due-clear").is_none());
    click(cx, "due");
    click(cx, "due-calendar:2026-10-21");
    assert!(is_open(&view, cx));
    assert_eq!(value(&view, cx), Value::Single(Some(october(20))));

    set(&view, cx, |view| view.disabled = true);
    assert!(!is_open(&view, cx), "it closes with the field");
    click(cx, "due");
    assert!(!is_open(&view, cx));
    assert_eq!(view.read_with(cx, |view, _| view.asked), 0);
}

#[gpui::test]
fn the_app_may_refuse_or_take_the_field_away(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| view.refuse = true);
    click(cx, "due");
    click(cx, "due-calendar:2026-10-21");
    assert_eq!(value(&view, cx), Value::Single(None));
    assert!(!is_open(&view, cx));

    click(cx, "due");
    set(&view, cx, |view| view.shown = false);
    assert!(rect(cx, "due-calendar").is_none());
    set(&view, cx, |view| view.shown = true);
    if is_open(&view, cx) {
        press(cx, "escape");
    }
    click(cx, "due");
    assert!(rect(cx, "due-calendar").is_some());
}

#[gpui::test]
fn the_calendar_hangs_from_the_start_of_the_field(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(Some(october(20))));
    let field = rect(cx, "due-field").unwrap();
    click(cx, "due");
    let calendar = rect(cx, "due-calendar").unwrap();
    let presets = rect(cx, "due-popup-preset-0").unwrap();
    assert_eq!(calendar.top(), field.bottom() + px(4.));
    assert!(presets.left() > field.left() && presets.right() < calendar.left());
    press(cx, "escape");
    set(&view, cx, |view| view.rtl = true);
    click(cx, "due");
    let presets = rect(cx, "due-popup-preset-0").unwrap();
    assert!(presets.right() < field.right());
    assert!(presets.left() > rect(cx, "due-calendar").unwrap().right());
}

#[gpui::test]
fn presets_wrap_above_the_calendar_in_a_narrow_window(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Range(None));
    set(&view, cx, |view| {
        view.more = 2;
        view.pad = 20.;
    });
    for rtl in [false, true] {
        set(&view, cx, |view| view.rtl = rtl);
        cx.simulate_resize(size(px(320.), px(900.)));
        cx.run_until_parked();
        click(cx, "due");
        let calendar = rect(cx, "due-calendar").unwrap();
        assert!(calendar.left() >= px(0.) && calendar.right() <= px(320.));
        let presets = [
            "due-popup-preset-0",
            "due-popup-preset-1",
            "due-popup-preset-2",
            "due-popup-preset-3",
        ]
        .map(|key| rect(cx, key).unwrap());
        for preset in presets {
            assert!(preset.bottom() < calendar.top());
            assert!(preset.left() >= calendar.left() && preset.right() <= calendar.right());
        }
        let [first, second, .., last] = presets;
        assert_eq!(first.top(), second.top());
        assert_eq!(first.left() > second.left(), rtl);
        assert!(last.top() >= first.bottom(), "it wraps");
        click(cx, "due-popup-preset-3");
        assert_eq!(value(&view, cx), range(1, 16));

        cx.simulate_resize(size(px(1000.), px(900.)));
        cx.run_until_parked();
        click(cx, "due");
        let (calendar, last) = (
            rect(cx, "due-calendar").unwrap(),
            rect(cx, "due-popup-preset-3").unwrap(),
        );
        assert!(last.top() > calendar.top(), "beside it with more room");
        press(cx, "escape");
    }
}

#[gpui::test]
fn several_dates_keep_it_open(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Multiple(vec![]));
    click(cx, "due");
    click(cx, "due-calendar:2026-10-21");
    click(cx, "due-calendar:2026-10-05");
    assert!(is_open(&view, cx));
    assert_eq!(
        value(&view, cx),
        Value::Multiple(vec![october(5), october(21)])
    );
    click(cx, "due-calendar:2026-10-05");
    assert_eq!(value(&view, cx), Value::Multiple(vec![october(21)]));
}
