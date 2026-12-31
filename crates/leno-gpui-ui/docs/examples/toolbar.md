The bar takes one Tab stop. Arrow keys, Home and End move between its controls and skip the disabled ones.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{ButtonKind, Toolbar, theme, toolbar::Item};

#[derive(Default)]
struct Editor {
    bold: bool,
    changed: bool,
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let undo = Item::button("undo", "Undo", cx.listener(|view, _, _, cx| {
            view.changed = false;
            cx.notify();
        }));
        let share = Item::button("share", "Share", |_, _, _| {});

        Toolbar::new(theme(false), "format", "Formatting")
            .toggle("bold", "Bold", self.bold, cx.listener(|view, on: &bool, _, cx| {
                view.bold = *on;
                view.changed = true;
                cx.notify();
            }))
            .separator()
            .item(undo.enabled(self.changed))
            .item(share.kind(ButtonKind::Outline))
            .build(window, cx)
    }
}
```

Name controls that belong together with `group`.
