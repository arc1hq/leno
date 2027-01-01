The rules say what can be picked. The value says what is, and its variant is the mode: one date, several, or a range.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{Calendar, calendar::{Date, DateRange, Model, Rules, Value}, theme};

struct Trip {
    calendar: Model,
    stay: Value,
    today: Date,
}

impl Trip {
    fn new(today: Date, cx: &App) -> Self {
        let week = DateRange::new(today, today.add_days(6));
        Self { calendar: Model::new(cx), stay: Value::Range(Some(week)), today }
    }
}

impl Render for Trip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rules = Rules { min: Some(self.today), months: 2, ..Rules::new(self.today) };
        Calendar::new(theme(false), "stay", "Stay", rules)
            .build(&self.calendar, &self.stay, cx.listener(|view, value: &Value, _, cx| {
                view.stay = value.clone();
                cx.notify();
            }), window, cx)
    }
}
```

`unavailable` takes a closure that owns its data, such as the days that are sold out. `slot` draws something small under each day. Give its text to `describe` as well, so that assistive technology reads it. `month_select` puts lists of months and years in the heading.

The app supplies the current date. `names` takes the words of another language, and `rtl` mirrors the days.
