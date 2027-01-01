The field opens a calendar. It closes once a date or both ends of a range are picked. Pass the same options to `Model::new`, `DatePicker::new` and `Model::on`.

```rust
use leno_rune::overlay;
use leno_rune_ui::{DatePicker, date_picker::{Date, DateRange, Model, Options, Preset, Rules, Value}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Report {
    period: Model,
    today: Date,
}

fn options(today: Date) -> Options<'static> {
    let rules = Rules { max: Some(today), ..Rules::new(today) };
    Options::new("period", rules)
}

fn view(report: &Report, _: &mut Cx<Report>) -> El {
    let today = report.today;
    let last = |days| Value::Range(Some(DateRange::new(today.add_days(1 - days), today)));
    let days = options(today);
    let picker = DatePicker::new(theme(false), "Period", &days)
        .description("The days that the report covers.")
        .presets([Preset::new("Today", last(1)), Preset::new("Last 7 days", last(7))])
        .clear("Clear the period")
        .build(&report.period, |s: &mut Report| &mut s.period, |s, event, tx| {
            s.period.on(event, &options(s.today), tx);
        });
    overlay::root(col().w(280.0).child(picker))
}

let today = Date::new(2026, 10, 16).unwrap();
let period = Model::new(Value::Range(None), &options(today));
let mut app = Runtime::new(Report { period, today }, view, (600.0, 500.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Enter, Key::Left, Key::Enter, Key::Right, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
let period = DateRange::new(today.add_days(-1), today);
assert_eq!(*app.state.period.value(), Value::Range(Some(period)));
assert!(!app.state.period.is_open());
```

Use `Value::Single` for one date. `calendar` sets the options of the calendar inside. Set `Rules::status` to `Status::ReadOnly` to let people look without picking. Close the model when you disable the field.

To let people type the date as well, give the model a `Format`:

```rust
use leno_rune::overlay;
use leno_rune_ui::{DatePicker, date_picker::{Date, DateRange, Format, Model, Options, Rules, Value}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Trip {
    days: Model,
    today: Date,
}

fn options(today: Date) -> Options<'static> {
    let rules = Rules { min: Some(today), ..Rules::new(today) };
    Options::new("trip", rules)
}

fn view(trip: &Trip, _: &mut Cx<Trip>) -> El {
    let days = options(trip.today);
    let picker = DatePicker::new(theme(false), "Trip", &days)
        .ends("Arrival", "Departure")
        .build(&trip.days, |s: &mut Trip| &mut s.days, |s, event, tx| {
            s.days.on(event, &options(s.today), tx);
        });
    overlay::root(col().w(280.0).child(picker))
}

let today = Date::new(2026, 10, 16).unwrap();
let days = Model::new(Value::Range(None), &options(today)).typed(&Format::iso_date());
let mut app = Runtime::new(Trip { days, today }, view, (600.0, 500.0), Env::default());
app.frame(0.0);
app.key(Key::Tab.into());
app.frame(0.0);
for digit in "2026102020261024".chars() {
    app.key(Key::Text(digit.to_string()).into());
    app.frame(0.0);
}
let days = DateRange::new(today.add_days(4), today.add_days(8));
assert_eq!(*app.state.days.value(), Value::Range(Some(days)));
```

A full date moves the calendar, and a picked day fills the field. A typed date that the rules forbid stays in the field and says why, and the value is empty until it is right. `explain` words these errors. Call `Model::set_value` to drop what was typed, such as when a form is reset. Several dates always use the button.
