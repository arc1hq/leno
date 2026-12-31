Keep a model in the view and pass each pressed key to it. `Model::single` closes one item when another opens.

```rust
use gpui::{Context, Window, div, prelude::*};
use leno_gpui_ui::{Accordion, accordion::{Input, Model}, theme};

struct Questions {
    // Start with `Model::single()`, or `Model::new()` to let several stay open.
    open: Model,
}

impl Render for Questions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let answer = |text: &'static str| div().text_color(style.muted).child(text);
        Accordion::new(style)
            .item("trial", "Can I try it first?", answer("Yes, for 14 days."))
            .item("export", "Can I export my data?", answer("Yes, as a zip file."))
            .build(
                "questions",
                &self.open,
                cx.listener(|view, key: &str, _, cx| {
                    view.open.on(&key.to_owned(), Input::Toggle);
                    cx.notify();
                }),
                window,
                cx,
            )
    }
}
```
