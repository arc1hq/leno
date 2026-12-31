```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{Panel, Popup, theme};

struct Editor {
    discard: Popup,
    draft: String,
}

impl Editor {
    fn new(cx: &App) -> Self {
        Self {
            discard: Popup::alert_dialog("discard", cx),
            draft: "Project brief".into(),
        }
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Panel::new(theme(false), "Discard draft", "Discard changes?",
            "This clears the current draft.", "Cancel")
            .disabled(self.draft.is_empty())
            .confirm("Discard", cx.listener(|editor, _, _, cx| {
                editor.draft.clear();
                cx.notify();
            }))
            .build(&self.discard, window, cx)
    }
}
```
