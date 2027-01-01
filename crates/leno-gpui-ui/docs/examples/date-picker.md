The field opens a calendar. It closes once a date or both ends of a range are picked.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{DatePicker, date_picker::{Date, DateRange, Model, Preset, Rules, Value}, theme};

struct Report {
    picker: Model,
    period: Value,
    today: Date,
}

impl Report {
    fn new(today: Date, cx: &App) -> Self {
        Self { picker: Model::new("period", cx), period: Value::Range(None), today }
    }
}

impl Render for Report {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = self.today;
        let last = |days| Value::Range(Some(DateRange::new(today.add_days(1 - days), today)));
        let rules = Rules { max: Some(today), ..Rules::new(today) };
        DatePicker::new(theme(false), "period", "Period", rules)
            .description("The days that the report covers.")
            .presets([Preset::new("Today", last(1)), Preset::new("Last 7 days", last(7))])
            .calendar(|calendar| calendar.month_select(true))
            .clear("Clear the period")
            .build(&self.picker, &self.period, cx.listener(|view, value: &Value, _, cx| {
                view.period = value.clone();
                cx.notify();
            }), window, cx)
    }
}
```

Use `Value::Single` for one date. `calendar` sets the options of the calendar inside. Set `Rules::status` to `Status::ReadOnly` to let people look without picking.

To let people type the date as well, give the model a `Format`:

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{DatePicker, date_picker::{Date, Format, Model, Rules, Value}, theme};

struct Trip {
    picker: Model,
    days: Value,
    today: Date,
}

impl Trip {
    fn new(today: Date, cx: &App) -> Self {
        let picker = Model::new("trip", cx).typed(Format::date());
        Self { picker, days: Value::Range(None), today }
    }
}

impl Render for Trip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rules = Rules { min: Some(self.today), ..Rules::new(self.today) };
        DatePicker::new(theme(false), "trip", "Trip", rules)
            .ends("Arrival", "Departure")
            .build(&self.picker, &self.days, cx.listener(|trip, value: &Value, _, cx| {
                trip.days = value.clone();
                cx.notify();
            }), window, cx)
    }
}
```

A full date moves the calendar, and a picked day fills the field. A typed date that the rules forbid stays in the field and says why, and the value is empty until it is right. `explain` words these errors. Call `Model::reset` to drop what was typed, such as when a form is reset. Several dates always use the button.
