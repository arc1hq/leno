Pass events in the order to show them, with times in your own words.

```rust
use leno_rune_ui::{Timeline, label, theme, theme::TYPE, timeline::Event};
use rune::El;

fn parcel() -> El {
    let style = theme(false);
    let events = [
        Event::new("placed", "Order placed").time("09:12").heading("Monday"),
        Event::new("sent", "Sent")
            .time("15:40")
            .content(label("Two parcels", TYPE.body, style.muted).wrap()),
        Event::new("here", "Delivered").time("Expected at 18:00").heading("Tuesday"),
    ];
    Timeline::new(style, "parcel", "Parcel", events)
        .pending(true)
        .build()
}

let _ = parcel();
```

`pending` marks the last event as still to come. Give an event an `icon` to replace its dot.
