```rust
use gpui::{App, Context, Window, div, prelude::*};
use leno_gpui_ui::{Panel, Popup, theme};

struct FileInfo {
    details: Popup,
}

impl FileInfo {
    fn new(cx: &App) -> Self {
        Self { details: Popup::dialog("details", cx) }
    }
}

impl Render for FileInfo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Panel::new(theme(false), "File details", "Project brief.pdf",
            "PDF document", "Close")
            .content(div().child("2.4 MB"))
            .build(&self.details, window, cx)
    }
}
```
