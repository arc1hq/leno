The model holds the choice. `on_change` receives the chosen keys.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{Listbox, listbox::{Item, Model, Row}, theme};

struct Settings {
    language: Model,
    saved: Vec<String>,
}

impl Settings {
    fn new(cx: &App) -> Self {
        Self { language: Model::single(Some("en".into()), cx), saved: vec!["en".into()] }
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = [
            Row::Item(Item::new("en".into(), "English")),
            Row::Item(Item::new("fr".into(), "French")),
            Row::Item(Item::new("la".into(), "Latin").enabled(false)),
        ];
        Listbox::new("language", "Language").build(
            theme(false), &self.language, &rows,
            cx.listener(|view, keys: &[String], _, cx| {
                view.saved = keys.to_vec();
                cx.notify();
            }), window, cx)
    }
}
```

Use `Model::multiple` to choose several. For headings, name the groups with `groups` and put a `Row::Label` before the items of each one.
