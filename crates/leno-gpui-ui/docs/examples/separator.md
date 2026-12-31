A horizontal line fills its parent’s width. A vertical one stretches to its row’s height.

```rust
use gpui::{IntoElement, div, prelude::*, px};
use leno_gpui_ui::{Separator, theme};

fn workspace() -> impl IntoElement {
    let style = theme(false);
    let links = div()
        .flex()
        .gap(px(12.))
        .child("Files")
        .child(Separator::vertical(style).build())
        .child("People");
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child("Workspace")
        .child(Separator::horizontal(style).build())
        .child(links)
}
```
