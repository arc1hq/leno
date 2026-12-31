The model keeps the share of each pane. It fills its parent, so give the parent a size.

```rust
use gpui::{Context, Window, div, prelude::*, px};
use leno_gpui_ui::{Resizable, resizable::{Model, Pane}, theme};

struct Project {
    panes: Model,
}

impl Project {
    fn new() -> Self {
        Self { panes: Model::new("panes") }
    }
}

impl Render for Project {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panes = Resizable::new(theme(false), "panes", "Project")
            .pane("Files", Pane::new(0.25).min(120.).collapsible(), div().child("main.rs"))
            .pane("Preview", Pane::new(0.75), div().child("fn main() {}"))
            .build(&self.panes, window, cx);

        div().w(px(480.)).h(px(240.)).child(panes)
    }
}
```

A double click on a divider, or Return, hides the collapsible pane before it. A hidden pane drops its content.

To restore a layout, save the shares that `on_resize` receives and pass them to `Model::restored`.
