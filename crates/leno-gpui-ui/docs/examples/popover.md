```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{Panel, Popup, theme};

struct Guide {
    info: Popup,
}

impl Guide {
    fn new(cx: &App) -> Self {
        Self { info: Popup::popover("sharing", cx) }
    }
}

impl Render for Guide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Panel::new(theme(false), "Sharing options", "Link access",
            "Anyone with the link can view this file.", "Got it")
            .build(&self.info, window, cx)
    }
}
```
