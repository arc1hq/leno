#![cfg(test)]

use gpui::{
    Bounds, ClipboardItem, Context, Entity, Focusable, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    DatePicker,
    date_picker::{Date, DateRange, Format, Model, Rules, Status, Value},
    theme,
};

fn october(day: u8) -> Date {
    Date::new(2026, 10, day).unwrap()
}

fn range(from: u8, to: u8) -> Value {
    Value::Range(Some(DateRange::new(october(from), october(to))))
}

struct Form {
    model: Model,
    value: Value,
    rules: Rules<'static>,
    disabled: bool,
    refuse: bool,
    rtl: bool,
    wide: f32,
    heard: Vec<Value>,
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = DatePicker::new(
            theme(false).with_motion_scale(0.),
            "trip",
            "Trip",
            self.rules,
        )
        .disabled(self.disabled)
        .rtl(self.rtl)
        .clear("Clear the trip")
        .ends("From", "To")
        .build(
            &self.model.clone(),
            &self.value.clone(),
            cx.listener(|view, value: &Value, _, cx| {
                view.heard.push(value.clone());
                if !view.refuse {
                    view.value = value.clone();
                }
                cx.notify();
            }),
            window,
            cx,
        );
        let after = div().id("after").tab_index(0).size(px(20.));
        let field = div().w(px(self.wide)).child(picker);
        div().size_full().p(px(100.)).child(field).child(after)
    }
}

struct Test<'a> {
    view: Entity<Form>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Test<'a> {
    fn new(cx: &'a mut TestAppContext, value: Value) -> Self {
        let (view, cx) = cx.add_window_view(|_, cx| Form {
            model: Model::new("trip", cx).typed(Format::date()),
            value,
            rules: Rules::new(october(16)),
            disabled: false,
            refuse: false,
            rtl: false,
            wide: 300.,
            heard: Vec::new(),
        });
        cx.simulate_resize(size(px(1000.), px(900.)));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Form)) {
        self.view.update(self.cx, |view, cx| {
            change(view);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn rect(&mut self, key: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(key)
    }

    fn click(&mut self, key: &'static str) {
        let at = self.rect(key).unwrap().center();
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn paste(&mut self, text: &str) {
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.keys("secondary-v");
    }

    fn focus(&mut self) {
        let view = self.view.clone();
        self.cx
            .update(|window, cx| view.read(cx).model.focus_handle(cx).focus(window, cx));
        self.cx.run_until_parked();
    }

    fn blur(&mut self) {
        self.cx.update(Window::blur);
        self.cx.run_until_parked();
    }

    fn value(&self) -> Value {
        self.view.read_with(self.cx, |view, _| view.value.clone())
    }

    fn heard(&mut self) -> Vec<Value> {
        self.view
            .update(self.cx, |view, _| std::mem::take(&mut view.heard))
    }

    fn is_open(&self) -> bool {
        self.view.read_with(self.cx, |view, _| view.model.is_open())
    }

    fn month(&self) -> String {
        let month = |view: &Form| view.model.calendar().month();
        let month = self.view.read_with(self.cx, |view, _| month(view));
        month.unwrap().to_string()
    }

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap()
    }
}

#[gpui::test]
fn a_typed_date_moves_the_calendar(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Single(None));
    t.focus();
    t.write("1225202");
    assert_eq!(t.heard(), [], "nothing until the date is whole");
    t.write("6");
    let christmas = Value::Single(Date::new(2026, 12, 25));
    assert_eq!(t.heard(), std::slice::from_ref(&christmas));
    assert_eq!(t.value(), christmas);

    t.keys("alt-down");
    assert!(t.is_open());
    assert_eq!(t.month(), "2026-12");
    t.keys("right enter");
    assert!(!t.is_open());
    assert_eq!(t.value(), Value::Single(Date::new(2026, 12, 26)));
    let tree = t.tree();
    assert!(tree.contains("\"26\""), "the field follows: {tree}");

    // Focus is back in the part it came from.
    t.keys("down");
    assert_eq!(t.value(), Value::Single(Date::new(2025, 12, 26)));
}

#[gpui::test]
fn a_picked_day_fills_the_field(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Single(None));
    t.click("trip-open");
    assert!(t.is_open());
    t.click("trip-calendar:2026-10-21");
    assert!(!t.is_open());
    assert_eq!(t.heard(), [Value::Single(Some(october(21)))]);
    t.focus();
    t.keys("up");
    assert_eq!(t.value(), Value::Single(Date::new(2026, 11, 21)));

    // A press in the field closes the calendar and goes there.
    t.click("trip-open");
    t.click("trip-day");
    assert!(!t.is_open());
    t.keys("up");
    assert_eq!(t.value(), Value::Single(Date::new(2026, 11, 22)));
}

#[gpui::test]
fn a_date_that_is_not_allowed_stays_with_its_reason(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Single(Some(october(20))));
    t.set(|view| {
        view.rules.min = Some(october(5));
        view.rules.unavailable = &|date| date == Date::new(2026, 11, 20).unwrap_or(Date::MIN);
    });
    t.focus();
    t.write("11");
    assert_eq!(t.heard(), [Value::Single(None)], "the app gets no bad date");
    assert!(!t.tree().contains("not available"), "not while typing");
    t.blur();
    let tree = t.tree();
    assert!(tree.contains("This date is not available."), "{tree}");
    assert!(tree.contains("November"), "{tree}");

    // The calendar opens where the date is, so that another is close.
    t.click("trip-open");
    assert_eq!(t.month(), "2026-11");
    t.keys("escape");
    assert!(t.tree().contains("November"));

    t.focus();
    t.write("10");
    assert_eq!(t.heard(), [Value::Single(Some(october(20)))]);
    t.write("01");
    t.blur();
    assert!(t.tree().contains("Enter 10/05/2026 or later."));
    assert_eq!(t.value(), Value::Single(None));

    // A form that is reset shows its value again.
    t.set(|view| view.model.reset());
    let tree = t.tree();
    assert!(!tree.contains("or later"), "{tree}");
    assert!(!tree.contains("October"), "{tree}");
}

#[gpui::test]
fn a_range_is_typed_pasted_and_picked(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Range(None));
    t.focus();
    t.write("10102026");
    assert_eq!(t.heard(), []);
    t.write("10122026");
    assert_eq!(t.heard(), [range(10, 12)]);

    t.paste("Oct 20 \u{2013} Oct 22, 2026");
    assert_eq!(t.value(), range(20, 22));
    t.paste("sometime");
    assert_eq!(t.value(), range(20, 22));
    assert!(t.tree().contains("The pasted text is not a date."));

    t.click("trip-open");
    t.click("trip-calendar:2026-10-05");
    t.click("trip-calendar:2026-10-07");
    assert_eq!(t.value(), range(5, 7));
    let tree = t.tree();
    assert!(!tree.contains("pasted text"), "{tree}");
    assert!(tree.contains("From") && tree.contains("To"), "{tree}");
}

#[gpui::test]
fn a_range_says_what_is_wrong_with_it_as_a_whole(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Range(None));
    t.set(|view| {
        view.rules.min_days = 3;
        view.rules.max_days = Some(7);
        view.rules.unavailable = &|date| date == Date::new(2026, 10, 15).unwrap_or(Date::MIN);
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
        t.focus();
        t.paste(text);
        let tree = t.tree();
        assert!(!tree.contains(error), "{text} while typing: {tree}");
        t.blur();
        let tree = t.tree();
        assert!(tree.contains(error), "{text}: {tree}");
        assert_eq!(t.value(), Value::Range(None));
    }
    t.click("trip-clear");
    t.write("10052026");
    t.blur();
    assert!(t.tree().contains("Enter both dates."));
}

#[gpui::test]
fn the_app_may_refuse_and_change_the_value(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Single(Some(october(20))));
    t.set(|view| view.refuse = true);
    t.focus();
    t.write("12");
    assert_eq!(t.heard(), [Value::Single(Date::new(2026, 12, 20))]);
    let tree = t.tree();
    assert!(tree.contains("October") && !tree.contains("December"));

    t.set(|view| view.value = Value::Single(Date::new(2026, 3, 4)));
    assert!(t.tree().contains("March"));
    assert_eq!(t.heard(), []);
    t.set(|view| view.refuse = false);
    t.click("trip-clear");
    assert_eq!(t.heard(), [Value::Single(None)]);
    assert!(t.rect("trip-clear").is_none());
    t.write("1");
    assert!(t.rect("trip-clear").is_some(), "focus is in the field");
}

#[gpui::test]
fn a_disabled_field_takes_nothing_and_a_read_only_one_opens(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Single(Some(october(20))));
    t.set(|view| view.rules.status = Status::ReadOnly);
    t.focus();
    t.write("12");
    t.keys("alt-down");
    assert!(t.is_open());
    t.click("trip-calendar:2026-10-21");
    assert_eq!(t.heard(), []);
    assert!(t.rect("trip-clear").is_none());
    t.set(|view| view.disabled = true);
    assert!(!t.is_open());
    t.click("trip-open");
    assert!(!t.is_open());
}

#[gpui::test]
fn the_calendar_hangs_from_the_box_in_both_directions(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Single(Some(october(20))));
    let field = t.rect("trip-field").unwrap();
    let button = t.rect("trip-open").unwrap();
    assert!(field.right() - button.right() < px(6.));
    t.click("trip-open");
    let calendar = t.rect("trip-calendar").unwrap();
    assert_eq!(calendar.top(), field.bottom() + px(4.));
    t.keys("escape");
    t.set(|view| view.rtl = true);
    let button = t.rect("trip-open").unwrap();
    assert!(button.left() - field.left() < px(6.));
    let year = t.rect("trip-year").unwrap();
    assert!(field.right() - year.right() < px(20.));
}

#[gpui::test]
fn several_dates_keep_the_button(cx: &mut TestAppContext) {
    let mut t = Test::new(cx, Value::Multiple(vec![october(5)]));
    assert!(t.rect("trip-open").is_none() && t.rect("trip-month").is_none());
    t.click("trip");
    assert!(t.is_open());
}
