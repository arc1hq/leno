Rename something where it stands. The view keeps the name, and the model keeps the draft.

```rust
use gpui::{Context, Entity, SharedString, Window, prelude::*};
use leno_gpui_ui::{Editable, editable::{Model, Save}, theme, theme::TYPE};

struct Project {
    name: SharedString,
    edit: Entity<Model<()>>,
}

impl Project {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let edit = cx.new(|cx| Model::new(window, cx));
        edit.update(cx, |edit, _| {
            edit.set_check(|(), text, _| {
                if text.trim().is_empty() {
                    return Err("Enter a name".into());
                }
                Ok(())
            });
        });
        cx.subscribe(&edit, |view, _, save: &Save<()>, cx| {
            view.name = save.text.clone();
            cx.notify();
        }).detach();
        Self { name: "Website".into(), edit }
    }
}

impl Render for Project {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Editable::new(theme(false), "name", "Project name")
            .font(TYPE.heading)
            .build(&self.edit, (), self.name.clone(), window, cx)
    }
}
```

For a list, keep one model, pass each row's id as the item, and find the row by `Save::item`. If names are saved elsewhere, show `.pending(true)` until the answer comes, and call `Model::reopen` with the draft and a reason if it fails.
