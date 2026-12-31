```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{Editor, Input, InputEvent, theme};

struct Form {
    name: Entity<Editor>,
    saved: String,
}

impl Form {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe(&name, |form, editor, event: &InputEvent, cx| {
            if *event == InputEvent::Submit {
                form.saved = editor.read(cx).text().trim().to_owned();
                cx.notify();
            }
        }).detach();
        Self { name, saved: String::new() }
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Input::new("name", "Project name")
            .placeholder("e.g. Website redesign")
            .clear("clear-name", "Clear name")
            .build(theme(false), &self.name, window, cx)
    }
}
```
