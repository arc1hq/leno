Store the chosen key. Use it for a few short options that all fit in one row.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{SegmentedControl, theme};

struct Calendar {
    range: String,
}

impl Render for Calendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        SegmentedControl::new(theme(false), "range", "Range")
            .option("day", "Day")
            .option("week", "Week")
            .option("month", "Month")
            .build(
                &self.range,
                cx.listener(|view, key: &str, _, cx| {
                    view.range = key.to_owned();
                    cx.notify();
                }),
            )
    }
}
```
