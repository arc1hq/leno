//! Demos of the calendar, the fields for dates and times, and the wheels.
use gpui::{AnyElement, App, Context, Entity, Role, SharedString, Window, div, prelude::*, px};
use leno_gpui_ui::{
    DateInput, DatePicker, Density, SegmentedControl, Status, TimeInput, WheelGroup, WheelPicker,
    calendar::{self, Calendar, Date, Rules, Value},
    date_input,
    date_picker::{self, Format, Preset},
    theme::{SPACE, TYPE},
    time_input::{self, Time},
    typography, wheel_picker,
};

use super::{Gallery, field_width, samples, wide};

pub struct Dates {
    mode: SharedString,
    pub week_numbers: bool,
    booked: bool,
    calendar: calendar::Model,
    pub stay: Value,
    pub picker: date_picker::Model,
    pub period: Value,
    pub typed: date_picker::Model,
    pub trip: Value,
    pub due: Entity<date_input::Model>,
    pub visit: [Entity<date_input::Model>; 2],
    reminder: Entity<time_input::Model>,
    departure: Entity<time_input::Model>,
    shift: [Entity<time_input::Model>; 2],
    pub wheels: [wheel_picker::Model; 3],
}

impl Dates {
    pub fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let today = samples::today();
        let mut field = |format, value: Option<date_input::Value>| {
            let field = cx.new(|cx| date_input::Model::new(format, value, window, cx));
            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            field
        };
        let time = |hour, minute| Time::new(hour, minute, 0).map(Into::into);
        let due = field(Format::date(), Some(samples::day(10, 30).into()));
        let visit = [(); 2].map(|()| field(Format::date(), None));
        let reminder = field(Format::time(), time(9, 0));
        let departure = field(Format::time_24(), time(18, 45));
        let shift = [time(22, 0), time(6, 0)].map(|time| field(Format::time_24(), time));
        let [hours, minutes, halves] = samples::pickup_times();
        let [hour, minute, half] = samples::PICKUP;
        let wheels = [
            wheel_picker::Model::new("hour", hours, hour, cx),
            wheel_picker::Model::new("minute", minutes, minute, cx),
            wheel_picker::Model::new("half", halves, half, cx),
        ];
        wheels[0].set_looping(true);
        wheels[0].set_disabled_options([samples::NOON], cx);
        wheels[1].set_looping(true);
        Self {
            mode: "range".into(),
            week_numbers: false,
            booked: true,
            calendar: calendar::Model::new(cx),
            stay: samples::range(samples::day(10, 26), samples::day(11, 4)),
            picker: date_picker::Model::new("period", cx),
            period: samples::range(today.add_days(-6), today),
            typed: date_picker::Model::new("trip", cx).typed(Format::date()),
            trip: Value::Range(None),
            due,
            visit,
            reminder,
            departure,
            shift,
            wheels,
        }
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        for picker in [&self.picker, &self.typed] {
            if picker.is_open() {
                picker.close(window, cx);
            }
        }
    }

    pub fn set_disabled(&self, disabled: bool, cx: &App) {
        for wheel in &self.wheels {
            wheel.set_disabled(disabled, cx);
        }
    }

    /// Fit the picked days to the mode and to the booked days.
    fn recast(&mut self) {
        let rules = Rules {
            unavailable: taken(self.booked),
            ..Rules::new(samples::today())
        };
        self.stay = samples::recast(&self.stay, &self.mode, &rules);
    }
}

fn taken(booked: bool) -> &'static dyn Fn(Date) -> bool {
    if booked {
        &samples::is_booked
    } else {
        &|_| false
    }
}

pub fn calendar(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let dates = &s.dates;
    let width = window.viewport_size().width;
    // Two months need this much room, also with week numbers.
    let months = if width < px(560.) { 1 } else { 2 };
    let rules = Rules {
        months,
        unavailable: taken(dates.booked),
        status: if s.disabled {
            Status::Disabled
        } else {
            Status::Enabled
        },
        ..Rules::new(samples::today())
    };
    let density = if width < px(280.) {
        Density::Compact
    } else {
        s.theme.density
    };
    let days = Calendar::new(s.theme, "stay", "Stay", rules)
        .week_numbers(dates.week_numbers)
        .density(density)
        .build(
            &dates.calendar,
            &dates.stay,
            cx.listener(|s, stay: &Value, _, cx| {
                s.dates.stay = stay.clone();
                cx.notify();
            }),
            window,
            cx,
        );

    let mut mode = SegmentedControl::new(s.theme, "mode", "What to pick").disabled(s.disabled);
    for (key, label) in samples::DAY_MODES {
        mode = mode.option(key, label);
    }
    let mode = mode.build(
        &dates.mode,
        cx.listener(|s, key: &str, _, cx| {
            s.dates.mode = key.to_owned().into();
            s.dates.recast();
            cx.notify();
        }),
    );
    let ui = s.controls();
    let weeks = ui.checkbox(
        "week-numbers",
        "Week numbers",
        dates.week_numbers,
        cx.listener(|s, on: &bool, _, cx| {
            s.dates.week_numbers = *on;
            cx.notify();
        }),
    );
    let booked = ui.checkbox(
        "booked",
        "Booked days",
        dates.booked,
        cx.listener(|s, on: &bool, _, cx| {
            s.dates.booked = *on;
            s.dates.recast();
            cx.notify();
        }),
    );
    let checks = div().flex().gap(px(SPACE.card)).child(weeks).child(booked);
    let settings = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap(px(SPACE.group))
        .max_w(width)
        .child(div().w(field_width(s, window)).child(mode))
        .child(checks);
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SPACE.stack))
        .child(settings)
        .child(div().flex().child(days))
        .into_any_element()
}

pub fn date_picker(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let today = samples::today();
    let past = Rules {
        max: Some(today),
        ..Rules::new(today)
    };
    let last = |days| samples::range(today.add_days(1 - days), today);
    let period = DatePicker::new(s.theme, "period", "Period", past)
        .description("Up to today.")
        .presets([
            Preset::new("Today", last(1)),
            Preset::new("Last 7 days", last(7)),
        ])
        .clear("Clear the period")
        .disabled(s.disabled)
        .build(
            &s.dates.picker,
            &s.dates.period,
            cx.listener(|s, period: &Value, _, cx| {
                s.dates.period = period.clone();
                cx.notify();
            }),
            window,
            cx,
        );

    let coming = Rules {
        min: Some(today),
        unavailable: &samples::is_booked,
        ..Rules::new(today)
    };
    let trip = DatePicker::new(s.theme, "trip", "Trip", coming)
        .description("Type the dates, or open the calendar.")
        .ends("Arrival", "Departure")
        .clear("Clear the trip")
        .disabled(s.disabled)
        .build(
            &s.dates.typed,
            &s.dates.trip,
            cx.listener(|s, trip: &Value, _, cx| {
                s.dates.trip = trip.clone();
                cx.notify();
            }),
            window,
            cx,
        );
    // The fields stay at the top, so that the calendar fits below them.
    let stage = window.viewport_size();
    let width = wide(300., window);
    div()
        .w(stage.width)
        .h(stage.height)
        .flex()
        .flex_wrap()
        .items_start()
        .content_start()
        .justify_center()
        .gap(px(SPACE.section))
        .pt(px(SPACE.section))
        .child(div().w(width).child(period))
        .child(div().w(width).child(trip))
        .into_any_element()
}

pub fn date_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let today = samples::today();
    let due = DateInput::new("due", "Due", today)
        .min(today)
        .description("Today or later.")
        .clear("due-clear", "Clear the due date")
        .disabled(s.disabled)
        .build(s.theme, &s.dates.due, window, cx);
    let [start, end] = &s.dates.visit;
    let visit = DateInput::new("visit", "Visit", today)
        .ends("Arrival", "Departure")
        .disabled(s.disabled)
        .build_range(s.theme, start, end, window, cx);
    // A range needs this much room, also in compact density.
    let width = (window.viewport_size().width - px(16.)).clamp(px(1.), px(248.));
    div()
        .flex()
        .flex_col()
        .gap(px(SPACE.section))
        .w(width)
        .child(due)
        .child(visit)
        .into_any_element()
}

pub fn time_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let reminder = TimeInput::new("reminder", "Remind me at")
        .disabled(s.disabled)
        .build(s.theme, &s.dates.reminder, window, cx);
    let departure = TimeInput::new("departure", "Train leaves at")
        .disabled(s.disabled)
        .build(s.theme, &s.dates.departure, window, cx);
    let [start, end] = &s.dates.shift;
    let shift = TimeInput::new("shift", "Night shift")
        .ends("Start", "End")
        .disabled(s.disabled)
        .build_range(s.theme, start, end, window, cx);
    div()
        .flex()
        .flex_col()
        .gap(px(SPACE.card))
        .w(field_width(s, window))
        .child(reminder)
        .child(departure)
        .child(shift)
        .into_any_element()
}

pub fn wheel_picker(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let names = ["Hour", "Minute", "AM or PM"];
    let mut group = WheelGroup::new(t, "Pickup time");
    for (name, model) in names.into_iter().zip(&s.dates.wheels) {
        let wheel = WheelPicker::new(t, name)
            .on_change(cx.listener(|_, _: &usize, _, cx| cx.notify()))
            .on_commit(cx.listener(|_, _: &usize, _, cx| cx.notify()));
        group = group.wheel(wheel, model);
    }
    let wheels = group.build("pickup", window, cx);
    let chosen = s.dates.wheels.each_ref().map(wheel_picker::Model::selected);
    let said: SharedString = samples::pickup_text(chosen).into();
    let said = typography(div(), TYPE.body_strong)
        .id("pickup-text")
        .role(Role::Status)
        .aria_label(said.clone())
        .child(said);
    let hint = typography(div(), TYPE.body)
        .text_color(t.muted)
        .child("No pickups at 12.");
    div()
        .flex()
        .flex_col()
        .items_center()
        .w(field_width(s, window))
        .child(wheels.mb(px(SPACE.group)))
        .child(said)
        .child(hint)
        .into_any_element()
}
