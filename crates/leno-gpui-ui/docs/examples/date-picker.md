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
