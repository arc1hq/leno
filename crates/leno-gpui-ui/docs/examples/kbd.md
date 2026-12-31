Pass one string per key. Add a label when a symbol has no spoken name.

```rust
use gpui::{IntoElement, div, prelude::*, px};
use leno_gpui_ui::{Kbd, theme};

fn search() -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child("Search")
        .child(Kbd::new(theme(false), &["⌘", "K"]).label("Command K").build())
}
```
