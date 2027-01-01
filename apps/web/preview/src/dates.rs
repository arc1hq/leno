//! Demos of the calendar, the fields for dates and times, and the wheels.

use crate::{Change, State, fields::field_width, samples};
use leno_rune_ui::{
    Controls, DateInput, DatePicker, SegmentedControl, Status, TimeInput, WheelGroup, WheelPicker,
    calendar::{self, Calendar, Value},
    date_input,
    date_picker::{self, Format, Options, Preset, Rules},
    label,
    theme::{Density, SPACE, TYPE},
    time_input::{self, Time},
    wheel_picker,
};
use rune::{El, Tx, col, row};

#[cfg(test)]
mod tests;

pub struct Dates {
    mode: String,
    week_numbers: bool,
    booked: bool,
    pub(super) stay: calendar::Model,
    pub(super) period: date_picker::Model,
    pub(super) trip: date_picker::Model,
    pub(super) due: date_input::Model,
    pub(super) visit: [date_input::Model; 2],
    pub(super) reminder: time_input::Model,
    pub(super) departure: time_input::Model,
    pub(super) shift: [time_input::Model; 2],
    pub(super) wheels: [wheel_picker::Model; 3],
    ready: bool,
}

impl Default for Dates {
    fn default() -> Self {
        let today = samples::today();
        let rules = Rules::new(today);
        let stay = samples::range(samples::day(10, 26), samples::day(11, 4));
        let week = samples::range(today.add_days(-6), today);
        let date = |date: calendar::Date| date_input::Model::new(Format::date(), Some(date.into()));
        let empty = || date_input::Model::new(Format::date(), None);
        let time = |format, hour, minute| {
            time_input::Model::new(format, Time::new(hour, minute, 0).map(Into::into))
        };
        let [hours, minutes, halves] = samples::pickup_times();
        let [hour, minute, half] = samples::PICKUP;
        Self {
            mode: "range".into(),
            week_numbers: false,
            booked: true,
            stay: calendar::Model::new(stay, &rules),
            period: date_picker::Model::new(week, &Options::new("period", rules)),
            trip: date_picker::Model::new(Value::Range(None), &Options::new("trip", rules))
                .typed(&Format::date()),
            due: date(samples::day(10, 30)),
            visit: [empty(), empty()],
            reminder: time(Format::time(), 9, 0),
            departure: time(Format::time_24(), 18, 45),
            shift: [
                time(Format::time_24(), 22, 0),
                time(Format::time_24(), 6, 0),
            ],
            wheels: [
                wheel_picker::Model::new("hour", hours, hour).looping(true),
                wheel_picker::Model::new("minute", minutes, minute).looping(true),
                wheel_picker::Model::new("half", halves, half),
            ],
            ready: false,
        }
    }
}

impl Dates {
    /// A wheel skips options only once the app runs.
    pub(super) fn poll(&mut self, tx: &Tx) -> bool {
        if self.ready {
            return false;
        }
        self.ready = true;
        self.wheels[0].set_disabled_options([samples::NOON], tx);
        true
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn set_disabled(&mut self, disabled: bool, tx: &mut Tx) {
        for wheel in &mut self.wheels {
            wheel.set_disabled(disabled, tx);
        }
        for picker in [&mut self.period, &mut self.trip] {
            if disabled && picker.is_open() {
                picker.close(tx);
            }
        }
    }

    pub(super) fn set_mode(&mut self, mode: String) {
        self.mode = mode;
        self.recast();
    }

    /// Fit the picked days to the mode and to the booked days.
    fn recast(&mut self) {
        let rules = Rules {
            unavailable: taken(self.booked),
            ..Rules::new(samples::today())
        };
        let next = samples::recast(self.stay.value(), &self.mode, &rules);
        self.stay.set_value(next);
    }
}

fn taken(booked: bool) -> &'static dyn Fn(calendar::Date) -> bool {
    if booked {
        &samples::is_booked
    } else {
        &|_| false
    }
}

pub fn calendar(s: &State) -> El {
    let dates = &s.dates;
    let (width, _) = s.stage.get();
    // Two months need this much room, also with week numbers.
    let months = if width < 560.0 { 1 } else { 2 };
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
    let options = calendar::Options::new("stay", rules);
    let density = if width < 280.0 {
        Density::Compact
    } else {
        s.theme.density
    };
    let days = Calendar::new(s.theme, "Stay", &options)
        .week_numbers(dates.week_numbers)
        .density(density)
        .build(&dates.stay, move |s: &mut State, event, tx| {
            s.dates.stay.on(event, &options, tx);
        });

    let mode = samples::DAY_MODES
        .into_iter()
        .fold(
            SegmentedControl::new(s.theme, "mode", "What to pick"),
            |control, (key, label)| control.option(key, label),
        )
        .disabled(s.disabled)
        .build(&dates.mode, |s: &mut State, key, tx| {
            s.queue(Change::Mode(key.into()), tx);
        });
    let ui = Controls::new(s.theme).disabled(s.disabled);
    let weeks = ui.checkbox(
        "week-numbers",
        "Week numbers",
        dates.week_numbers,
        |s: &mut State, on, _| s.dates.week_numbers = on,
    );
    let booked = ui.checkbox(
        "booked",
        "Booked days",
        dates.booked,
        |s: &mut State, on, _| {
            s.dates.booked = on;
            s.dates.recast();
        },
    );
    let checks = row().gap(SPACE.card).child(weeks).child(booked);
    let settings = row()
        .max_w_full()
        .flex_wrap()
        .center_y()
        .justify_center()
        .gap(SPACE.group)
        .child(col().w(field_width(s)).child(mode))
        .child(checks);
    col()
        .max_w_full()
        .items_center()
        .gap(SPACE.stack)
        .child(settings)
        .child(row().child(days))
}

pub fn date_picker(s: &State) -> El {
    let today = samples::today();
    let past = Options::new(
        "period",
        Rules {
            max: Some(today),
            ..Rules::new(today)
        },
    );
    let last = |days| samples::range(today.add_days(1 - days), today);
    let period = DatePicker::new(s.theme, "Period", &past)
        .description("Up to today.")
        .presets([
            Preset::new("Today", last(1)),
            Preset::new("Last 7 days", last(7)),
        ])
        .clear("Clear the period")
        .disabled(s.disabled)
        .build(
            &s.dates.period,
            |s: &mut State| &mut s.dates.period,
            move |s, event, tx| {
                s.dates.period.on(event, &past, tx);
            },
        );

    let coming = Options::new(
        "trip",
        Rules {
            min: Some(today),
            unavailable: &samples::is_booked,
            ..Rules::new(today)
        },
    );
    let trip = DatePicker::new(s.theme, "Trip", &coming)
        .description("Type the dates, or open the calendar.")
        .ends("Arrival", "Departure")
        .clear("Clear the trip")
        .disabled(s.disabled)
        .build(
            &s.dates.trip,
            |s: &mut State| &mut s.dates.trip,
            move |s, event, tx| {
                s.dates.trip.on(event, &coming, tx);
            },
        );
    let (stage, _) = s.stage.get();
    let (fields, width) = if stage < 660.0 {
        (col().items_center(), (stage - SPACE.card).min(300.0))
    } else {
        (row().items_start().justify_center(), 300.0)
    };
    // The fields stay at the top, so that the calendar fits below them.
    fields
        .w_full()
        .h_full()
        .gap(SPACE.section)
        .pt(SPACE.section)
        .child(col().w(width).child(period))
        .child(col().w(width).child(trip))
}

pub fn date_input(s: &State) -> El {
    let today = samples::today();
    let due = DateInput::new("due", "Due", today)
        .min(today)
        .description("Today or later.")
        .clear("due-clear", "Clear the due date")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.dates.due,
            |s: &mut State| &mut s.dates.due,
            |_, _, _| {},
        );
    let [start, end] = &s.dates.visit;
    let visit = DateInput::new("visit", "Visit", today)
        .ends("Arrival", "Departure")
        .disabled(s.disabled)
        .build_range(
            s.theme,
            start,
            end,
            |s: &mut State, end| match end {
                date_input::End::Start => &mut s.dates.visit[0],
                date_input::End::End => &mut s.dates.visit[1],
            },
            |_, _, _, _| {},
        );
    col()
        .w_full()
        // A range needs this much room, also in compact density.
        .max_w(248.0)
        .gap(SPACE.section)
        .child(due)
        .child(visit)
}

pub fn time_input(s: &State) -> El {
    let reminder = TimeInput::new("reminder", "Remind me at")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.dates.reminder,
            |s: &mut State| &mut s.dates.reminder,
            |_, _, _| {},
        );
    let departure = TimeInput::new("departure", "Train leaves at")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.dates.departure,
            |s: &mut State| &mut s.dates.departure,
            |_, _, _| {},
        );
    let [start, end] = &s.dates.shift;
    let shift = TimeInput::new("shift", "Night shift")
        .ends("Start", "End")
        .disabled(s.disabled)
        .build_range(
            s.theme,
            start,
            end,
            |s: &mut State, end| match end {
                time_input::End::Start => &mut s.dates.shift[0],
                time_input::End::End => &mut s.dates.shift[1],
            },
            |_, _, _, _| {},
        );
    col()
        .w_full()
        .max_w(field_width(s))
        .gap(SPACE.card)
        .child(reminder)
        .child(departure)
        .child(shift)
}

pub fn wheel_picker(s: &State) -> El {
    let t = s.theme;
    let wheels = ["Hour", "Minute", "AM or PM"]
        .into_iter()
        .zip(&s.dates.wheels)
        .enumerate()
        .fold(
            WheelGroup::new(t, "Pickup time"),
            |group, (at, (name, model))| {
                group.wheel(
                    WheelPicker::new(t, name),
                    model,
                    move |s: &mut State, event, tx| {
                        s.dates.wheels[at].on(event, tx);
                    },
                )
            },
        )
        .build::<State>("pickup");
    let chosen = s.dates.wheels.each_ref().map(wheel_picker::Model::selected);
    let said = label(samples::pickup_text(chosen), TYPE.body_strong, t.ink)
        .key("pickup-text")
        .role("status");
    let hint = label("No pickups at 12.", TYPE.body, t.muted);
    col()
        .w_full()
        .max_w(field_width(s))
        .gap(SPACE.group)
        .child(wheels)
        .child(col().items_center().child(said).child(hint))
}
