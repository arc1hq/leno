## GPUI checkbox

Both versions take the current value from the view. Commit the proposed value in the listener and call `cx.notify()` to render it. Return before assigning to reject the change.

### Headless

`choices::checkbox` sets the role, checked state and activation behavior on a GPUI element. Supply a stable ID, a label and the visual state.

```rust
use gpui::{Context, div, prelude::*};
use leno_gpui::choices::{Status, checkbox};

struct Settings { sync: bool }

fn sync(settings: &Settings, cx: &mut Context<Settings>) -> impl IntoElement {
    let face = div().id("sync").aria_label("Sync files")
        .child(if settings.sync { "Sync files: on" } else { "Sync files: off" });

    checkbox(face, settings.sync, Status::Enabled, cx.listener(|s, next, _, cx| {
        s.sync = *next;
        cx.notify();
    }))
}
```

### Styled

`Controls::checkbox` builds the mark, label and focus ring. Pass the same shared `Theme` as in Rune to `palette`.

```rust
use gpui::{Context, prelude::*};
use leno_gpui_ui::{Controls, palette, theme::Theme};

struct Settings { sync: bool }

fn sync(settings: &Settings, style: Theme, cx: &mut Context<Settings>) -> impl IntoElement {
    Controls::new(palette(style)).checkbox(
        "sync", "Sync files", settings.sync,
        cx.listener(|s, next, _, cx| {
            s.sync = *next;
            cx.notify();
        }),
    )
}
```
