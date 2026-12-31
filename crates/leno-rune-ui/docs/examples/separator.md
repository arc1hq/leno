A horizontal line fills its parent’s width. A vertical one stretches to its row’s height.

```rust
use leno_rune_ui::{Separator, label, theme};
use rune::{El, col, row};

fn view() -> El {
    let style = theme(false);
    let font = style.control().font;
    let link = |name| label(name, font, style.ink);
    col()
        .w_full()
        .gap(12.0)
        .child(label("Workspace", font, style.ink))
        .child(Separator::horizontal(style).build())
        .child(
            row()
                .gap(12.0)
                .child(link("Files"))
                .child(Separator::vertical(style).build())
                .child(link("People")),
        )
}

let _ = view();
```
