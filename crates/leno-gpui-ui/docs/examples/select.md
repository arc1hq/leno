```rust
use gpui::{App, Context, SharedString, Window, prelude::*};
use leno_gpui_ui::{select::{Item, Model, Select}, theme};

struct Role {
    field: Model,
    value: SharedString,
}

impl Role {
    fn new(cx: &App) -> Self {
        Self { field: Model::new("role", cx), value: "viewer".into() }
    }
}

impl Render for Role {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = [Item::new("viewer", "Viewer"), Item::new("editor", "Editor")];
        Select::new(theme(false), "Role").build(
            &self.field, &options, Some(&self.value),
            cx.listener(|view, key: &SharedString, _, cx| {
                view.value = key.clone();
                cx.notify();
            }), window, cx)
    }
}
```
