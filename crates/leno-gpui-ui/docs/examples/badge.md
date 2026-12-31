Choose a kind that matches what the text says.

```rust
use gpui::{IntoElement, prelude::*};
use leno_gpui_ui::{Badge, BadgeKind, theme};

fn invoice(paid: bool) -> impl IntoElement {
    let (kind, text) = if paid {
        (BadgeKind::Success, "Paid")
    } else {
        (BadgeKind::Danger, "Overdue")
    };
    Badge::new(theme(false), text).kind(kind).build()
}
```

### In a list

A badge takes its ID from its text and the place of the call. In a loop, add one that differs per row.

```rust
use gpui::{IntoElement, div, prelude::*};
use leno_gpui_ui::{Badge, theme};

fn counts(unread: &[usize]) -> impl IntoElement {
    div().children(unread.iter().enumerate().map(|(row, count)| {
        Badge::new(theme(false), count.to_string()).build().id(row)
    }))
}
```
