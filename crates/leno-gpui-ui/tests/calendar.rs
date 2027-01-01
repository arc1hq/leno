#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Focusable, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Pixels,
    Render, TestAppContext, VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    Calendar,
    calendar::{Date, DateRange, Day, Model, Month, Rules, Status, Value, Weekday, Weeks},
    theme,
};

fn day(year: u16, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn october(at: u8) -> Date {
    day(2026, 10, at)
}

fn range(from: u8, to: u8) -> Value {
    Value::Range(Some(DateRange::new(october(from), october(to))))
}

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Trip {
    model: Model,
    value: Value,
    rules: Rules<'static>,
    taken: Vec<Date>,
    refuse: bool,
    rtl: bool,
    selects: bool,
    prices: bool,
    asked: Vec<Value>,
}

impl Render for Trip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let taken = self.taken.clone();
        let price = |day: &Day| (!day.outside).then(|| div().child("$9").into_any_element());
        let calendar = Calendar::new(
            theme(false).with_motion_scale(0.),
            "trip",
            "Trip",
            self.rules,
        )
        .unavailable(move |date| taken.contains(&date))
        .rtl(self.rtl)
        .month_select(self.selects)
        .week_numbers(self.selects);
        let calendar = if self.prices {
            calendar.slot(price).describe(|_| Some("9 dollars".into()))
        } else {
            calendar
        };
        let calendar = calendar.build(
            &self.model.clone(),
            &self.value.clone(),
            cx.listener(|view, value: &Value, _, cx| {
                view.asked.push(value.clone());
                if !view.refuse {
                    view.value = value.clone();
                }
                cx.notify();
            }),
            window,
            cx,
        );
        div().size_full().flex().child(calendar)
    }
}

type View = Entity<Trip>;

fn open(cx: &mut TestAppContext, value: Value) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Trip {
        model: Model::new(cx),
        value,
        rules: Rules::new(october(16)),
        taken: Vec::new(),
        refuse: false,
        rtl: false,
        selects: false,
        prices: false,
        asked: Vec::new(),
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Trip)) {
    view.update(cx, |view, cx| {
        change(view);
        cx.notify();
    });
    cx.run_until_parked();
}

fn rect(cx: &mut VisualTestContext, part: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(String::leak(format!("trip:{part}")))
}

fn click(cx: &mut VisualTestContext, part: &str) {
    let at = rect(cx, part).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn hover(cx: &mut VisualTestContext, part: &str) {
    let at = rect(cx, part).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.run_until_parked();
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

fn is_focused(view: &View, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).is_focused(window))
}

fn value(view: &View, cx: &VisualTestContext) -> Value {
    view.read_with(cx, |view, _| view.value.clone())
}

fn month(view: &View, cx: &VisualTestContext) -> String {
    view.read_with(cx, |view, _| view.model.month().unwrap().to_string())
}

/// GPUI leaves Tab to the app.
fn tab(cx: &mut VisualTestContext, times: usize) {
    for _ in 0..times {
        cx.update(Window::focus_next);
        cx.run_until_parked();
    }
}

/// Buttons act once the key is up again.
fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    let keystroke = Keystroke::parse("enter").unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// What assistive technology hears about the window.
fn heard(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap()
}

#[gpui::test]
fn a_press_picks_a_day_and_the_app_may_refuse(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    click(cx, "2026-10-20");
    assert_eq!(value(&view, cx), Value::Single(Some(october(20))));
    assert!(is_focused(&view, cx), "the days take focus from a press");

    set(&view, cx, |view| view.refuse = true);
    click(cx, "2026-10-21");
    view.read_with(cx, |view, _| {
        assert_eq!(view.asked.last(), Some(&Value::Single(Some(october(21)))));
    });
    let tree = heard(cx);
    let selected = tree
        .lines()
        .filter(|line| line.contains("\"is_selected\": true"));
    assert!(selected.count() <= 1, "{tree}");
    assert_eq!(value(&view, cx), Value::Single(Some(october(20))));
}

#[gpui::test]
fn the_keyboard_reaches_every_day_from_one_tab_stop(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    tab(cx, 3);
    assert!(is_focused(&view, cx), "after the two buttons");
    cx.simulate_keystrokes("right down enter");
    assert_eq!(value(&view, cx), Value::Single(Some(october(24))));
    cx.simulate_keystrokes("home space");
    assert_eq!(value(&view, cx), Value::Single(Some(october(18))));
    cx.simulate_keystrokes("pagedown");
    assert_eq!(month(&view, cx), "2026-11");
    assert!(is_focused(&view, cx), "the month turned under it");
    cx.simulate_keystrokes("shift-pageup enter");
    assert_eq!(value(&view, cx), Value::Single(Some(day(2025, 11, 18))));

    let held = KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    };
    cx.simulate_event(held);
    assert_eq!(view.read_with(cx, |view, _| view.asked.len()), 3);
}

#[gpui::test]
fn the_buttons_turn_the_months_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| view.rules.max = Some(day(2026, 11, 10)));
    let before = rect(cx, "grid").unwrap();
    tab(cx, 2);
    enter(cx);
    assert_eq!(month(&view, cx), "2026-11");
    assert_eq!(
        rect(cx, "grid").unwrap(),
        before,
        "the layout does not jump"
    );
    enter(cx);
    assert_eq!(month(&view, cx), "2026-11");
    cx.update(Window::focus_prev);
    enter(cx);
    assert_eq!(month(&view, cx), "2026-10", "focus stayed in place");
    click(cx, "previous");
    assert_eq!(month(&view, cx), "2026-09");
}

#[gpui::test]
fn a_range_previews_under_the_pointer_and_escape_gives_it_up(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, range(2, 4));
    click(cx, "2026-10-10");
    assert_eq!(value(&view, cx), range(2, 4), "a start alone is no value");
    hover(cx, "2026-10-13");
    let tree = heard(cx);
    assert!(tree.contains("October 10, 2026, start of range"), "{tree}");
    assert!(tree.contains("October 13, 2026, end of range"), "{tree}");
    assert!(tree.contains("Oct 10, 2026, start of range"), "{tree}");

    cx.simulate_keystrokes("escape");
    let tree = heard(cx);
    assert!(tree.contains("October 4, 2026, end of range"), "{tree}");

    click(cx, "2026-10-14");
    click(cx, "2026-10-10");
    assert_eq!(value(&view, cx), range(10, 14), "in either order");
    assert!(
        heard(cx).contains("Oct 10, 2026 \\u2013 Oct 14, 2026") || {
            heard(cx).contains("Oct 10, 2026 \u{2013} Oct 14, 2026")
        }
    );
}

#[gpui::test]
fn days_that_cannot_be_picked_say_so(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| {
        view.taken = vec![october(17)];
        view.rules.min = Some(october(5));
    });
    click(cx, "2026-10-17");
    click(cx, "2026-10-02");
    assert_eq!(value(&view, cx), Value::Single(None));
    focus(&view, cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(value(&view, cx), Value::Single(None));
    let tree = heard(cx);
    assert!(tree.contains("October 17, 2026, unavailable"), "{tree}");
    assert!(tree.contains("October 16, 2026, today"), "{tree}");

    // A day that is taken while a range from it waits for its end.
    set(&view, cx, |view| {
        view.taken.clear();
        view.value = Value::Range(None);
    });
    click(cx, "2026-10-20");
    set(&view, cx, |view| view.taken = vec![october(20)]);
    click(cx, "2026-10-22");
    assert_eq!(value(&view, cx), Value::Range(None));
}

#[gpui::test]
fn a_disabled_calendar_ignores_people_and_a_read_only_one_lets_them_look(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(Some(october(20))));
    set(&view, cx, |view| view.rules.status = Status::ReadOnly);
    click(cx, "2026-10-21");
    click(cx, "next");
    assert_eq!(month(&view, cx), "2026-11");
    focus(&view, cx);
    cx.simulate_keystrokes("pageup enter");
    assert_eq!(month(&view, cx), "2026-10");
    assert!(is_focused(&view, cx));

    set(&view, cx, |view| view.rules.status = Status::Disabled);
    assert!(!is_focused(&view, cx));
    click(cx, "next");
    click(cx, "2026-10-21");
    assert_eq!(month(&view, cx), "2026-10");
    assert!(view.read_with(cx, |view, _| view.asked.is_empty()));
    tab(cx, 4);
    assert!(!is_focused(&view, cx));
}

#[gpui::test]
fn several_days_toggle_up_to_the_limit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Multiple(vec![]));
    set(&view, cx, |view| view.rules.limit = Some(2));
    for at in ["2026-10-12", "2026-10-05", "2026-10-20", "2026-10-12"] {
        click(cx, at);
    }
    assert_eq!(value(&view, cx), Value::Multiple(vec![october(5)]));
}

#[gpui::test]
fn months_stand_side_by_side_and_mirror(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| {
        view.rules.months = 2;
        view.rules.first_weekday = Weekday::Monday;
        view.rules.weeks = Weeks::Six;
    });
    let first = rect(cx, "2026-10").unwrap();
    let second = rect(cx, "2026-11").unwrap();
    assert_eq!(second.left() - first.right(), px(16.));
    assert_eq!(second.size, first.size);
    assert!(rect(cx, "2026-11-01").unwrap().left() > second.left());
    // 5 October 2026 is a Monday.
    assert_eq!(rect(cx, "2026-10-05").unwrap().left(), first.left());

    set(&view, cx, |view| view.rtl = true);
    let first = rect(cx, "2026-10").unwrap();
    assert!(first.left() > rect(cx, "2026-11").unwrap().left());
    assert_eq!(rect(cx, "2026-10-05").unwrap().right(), first.right());
    assert!(rect(cx, "previous").unwrap().left() > rect(cx, "next").unwrap().left());
    focus(&view, cx);
    cx.simulate_keystrokes("left enter");
    assert_eq!(value(&view, cx), Value::Single(Some(october(17))));
}

#[gpui::test]
fn the_heading_chooses_a_month_and_a_year(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| view.selects = true);
    let list = |cx: &mut VisualTestContext, key: &'static str| {
        let at = cx.debug_bounds(key).unwrap().center();
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();
    };
    tab(cx, 2);
    cx.simulate_keystrokes("enter");
    list(cx, "month:option:2");
    assert_eq!(month(&view, cx), "2026-03");
    tab(cx, 1);
    cx.simulate_keystrokes("enter");
    list(cx, "year:option:9");
    assert_eq!(month(&view, cx), "2025-03");
    let tree = heard(cx);
    assert!(tree.contains("March 2025"), "{tree}");
    assert!(tree.contains("Week 10"), "{tree}");
}

#[gpui::test]
fn a_slot_makes_every_day_taller_and_is_described(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    let plain = rect(cx, "2026-10-16").unwrap().size;
    assert_eq!(plain, size(px(32.), px(32.)));
    set(&view, cx, |view| view.prices = true);
    assert_eq!(rect(cx, "2026-10-16").unwrap().size.height, px(46.));
    assert!(heard(cx).contains("9 dollars"));
}

#[gpui::test]
fn the_app_shows_a_month_and_reveals_a_day(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| {
        view.model.show(Month::new(2027, 2).unwrap());
    });
    assert_eq!(month(&view, cx), "2027-02");
    set(&view, cx, |view| view.model.reveal(day(2026, 12, 24)));
    focus(&view, cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(value(&view, cx), Value::Single(Some(day(2026, 12, 24))));
}

#[gpui::test]
fn every_month_side_by_side_has_its_own_lists(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Value::Single(None));
    set(&view, cx, |view| {
        view.selects = true;
        view.rules.months = 2;
    });
    let click = |cx: &mut VisualTestContext, key: &'static str| {
        let at = cx.debug_bounds(key).unwrap().center();
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();
    };
    tab(cx, 4);
    cx.simulate_keystrokes("enter");
    click(cx, "month-1:option:9");
    assert_eq!(month(&view, cx), "2026-09", "October is the second month");
    tab(cx, 1);
    cx.simulate_keystrokes("enter down enter");
    assert_eq!(month(&view, cx), "2027-09");
}
