Disable each action when the history reaches its boundary.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{ButtonKind, Controls, theme};

struct History { position: usize, len: usize }

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Controls::new(theme(false));
        let undo = ui.disabled(self.position == 0).button(
            "undo", "Undo", ButtonKind::Outline,
            cx.listener(|history, _, _, cx| {
                history.position = history.position.saturating_sub(1);
                cx.notify();
            }),
        );
        let redo = ui.disabled(self.position >= self.len).button(
            "redo", "Redo", ButtonKind::Outline,
            cx.listener(|history, _, _, cx| {
                history.position = (history.position + 1).min(history.len);
                cx.notify();
            }),
        );
        ui.button_group("history", "Edit history", [undo, redo])
    }
}
```
