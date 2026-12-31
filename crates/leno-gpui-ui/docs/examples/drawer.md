A drawer opens from a `Popup::dialog`. Dragging its handle or header toward the edge closes it.

```rust
use gpui::{App, Context, Window, div, prelude::*};
use leno_gpui_ui::{Drawer, drawer::{Popup, Side}, theme};

struct Files {
    filters: Popup,
}

impl Files {
    fn new(cx: &App) -> Self {
        Self { filters: Popup::dialog("filters", cx) }
    }
}

impl Render for Files {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Drawer::new(theme(false), "Filters", "Filter files",
            "Choose the types to show.", "Done")
            .side(Side::Right)
            .content(div().child("Documents"))
            .build(&self.filters, window, cx)
    }
}
```
