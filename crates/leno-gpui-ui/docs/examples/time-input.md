`Format::time` has AM and PM, and `Format::time_24` counts hours to 23. People can type A or P from any part.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{TimeInput, theme, time_input::{Format, Model, Time}};

struct Reminder {
    at: Entity<Model>,
}

impl Reminder {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nine = Time::new(9, 0, 0).map(Into::into);
        Self { at: cx.new(|cx| Model::new(Format::time(), nine, window, cx)) }
    }
}

impl Render for Reminder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let office = TimeInput::new("at", "Remind me at");
        let office = match (Time::new(8, 0, 0), Time::new(18, 0, 0)) {
            (Some(opens), Some(closes)) => office.min(opens).max(closes),
            _ => office,
        };
        office.build(theme(false), &self.at, window, cx)
    }
}
```

Subscribe to `Event::Change` on the model and read its `value`. Once focus leaves, a time past the limits shows an error.

### Seconds

```rust
use leno_gpui_ui::time_input::Format;

let lap = Format::time_24().with_seconds();
```

`build_range` draws a start and an end in one box. Its end may be earlier than its start, as a night shift ends the next day.
