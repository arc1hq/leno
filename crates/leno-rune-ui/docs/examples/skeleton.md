Match the shapes to the content that replaces them, and mark their container as busy.

```rust
use leno_rune_ui::{Skeleton, theme};
use rune::{El, col, row};

fn loading_post() -> El {
    let style = theme(false);
    let lines = Skeleton::text(style, 2).build("post-lines");
    col()
        .w_full()
        .gap(16.0)
        .label("Post")
        .busy(true)
        .child(
            row()
                .center_y()
                .gap(12.0)
                .child(Skeleton::circle(style, 40.0).build("post-author"))
                .child(col().grow(1.0).min_w(0.0).child(lines)),
        )
        .child(Skeleton::block(style, 96.0).build("post-photo"))
}

let _ = loading_post();
```
