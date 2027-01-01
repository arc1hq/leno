Pass events in the order to show them, with times in your own words.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Timeline, theme, timeline::Event};

struct Parcel;

impl Render for Parcel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let events = [
            Event::new("placed", "Order placed").time("09:12").heading("Monday"),
            Event::new("sent", "Sent").time("15:40").content("Two parcels"),
            Event::new("here", "Delivered").time("Expected at 18:00").heading("Tuesday"),
        ];
        Timeline::new(theme(false), "parcel", "Parcel", events)
            .pending(true)
            .build(window, cx)
    }
}
```

`pending` marks the last event as still to come. Give an event an `icon` to replace its dot.
