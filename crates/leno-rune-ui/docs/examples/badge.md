Choose a kind that matches what the text says.

```rust
use leno_rune_ui::{Badge, BadgeKind, icons, theme};
use rune::El;

fn invoice(paid: bool) -> El {
    let style = theme(false);
    if paid {
        Badge::new(style, "Paid")
            .kind(BadgeKind::Success)
            .icon(&icons::CHECK)
            .build()
    } else {
        Badge::new(style, "Overdue").kind(BadgeKind::Danger).build()
    }
}

let _ = [invoice(true), invoice(false)];
```
