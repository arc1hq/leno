```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Controls, theme};

#[derive(Default)]
struct Settings {
    autosave: bool,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Controls::new(theme(false)).switch(
            "autosave", "Auto-save", self.autosave,
            cx.listener(|form, on, _, cx| {
                form.autosave = *on;
                cx.notify();
            }),
        )
    }
}
```
