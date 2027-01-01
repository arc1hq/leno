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
