Store the proposed state to open or close the panel.

```rust
use gpui::{Context, Window, div, prelude::*};
use leno_gpui_ui::{Collapsible, theme};

struct Recovery {
    open: bool,
}

impl Render for Recovery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let codes = div().text_color(style.muted).child("Each code works once.");
        Collapsible::new(style, "Recovery codes", self.open).build(
            "codes",
            codes,
            cx.listener(|view, open: &bool, _, cx| {
                view.open = *open;
                cx.notify();
            }),
            window,
            cx,
        )
    }
}
```
