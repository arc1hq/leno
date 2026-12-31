Match the shapes to the content that replaces them.

```rust
use gpui::{IntoElement, div, prelude::*, px};
use leno_gpui_ui::{Skeleton, theme};

fn loading_post() -> impl IntoElement {
    let style = theme(false);
    let lines = Skeleton::text(style, 2).build("post-lines");
    let author = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(Skeleton::circle(style, 40.).build("post-author"))
        .child(div().flex_1().child(lines));
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(author)
        .child(Skeleton::block(style, 96.).build("post-photo"))
}
```
