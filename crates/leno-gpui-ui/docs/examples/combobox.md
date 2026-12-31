```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{Combobox, combobox::{Event, Item, Model, Row}, theme};

struct Issue {
    tags: Entity<Model>,
    saved: Vec<String>,
}

impl Issue {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tags = cx.new(|cx| Model::multiple(vec!["docs".into()], window, cx));
        cx.subscribe(&tags, |view, tags, event: &Event, cx| {
            if *event == Event::Change {
                view.saved = tags.read(cx).chosen().to_vec();
                cx.notify();
            }
        }).detach();
        Self { tags, saved: vec!["docs".into()] }
    }
}

impl Render for Issue {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = [("bug", "Bug"), ("design", "Design"), ("docs", "Docs")]
            .map(|(key, label)| Row::Item(Item::new(key.into(), label)));
        Combobox::new("tags", "Tags")
            .placeholder("Add tags")
            .clear("Clear tags")
            .build(theme(false), &self.tags, &rows, window, cx)
    }
}
```

`Model::single` holds one choice and shows its label in the field. With `Model::multiple`, Backspace in an empty field removes the last chip, and Left moves to the chips.

When a server does the search, call `set_matching(Matching::External)` on the model. The list then shows the rows as you pass them. Read `text` from the model to know what to look up.
