Share one model between the triggers of a view. The card opens after the pointer rests on its trigger, or on keyboard focus, and stays open while the pointer or focus is inside.

```rust
use gpui::{App, Context, Window, div, prelude::*};
use leno_gpui_ui::{ButtonKind, Controls, HoverCard, hover_card::Model, theme};

struct Commit {
    card: Model,
}

impl Commit {
    fn new(cx: &App) -> Self {
        Self { card: Model::new("card", cx) }
    }
}

impl Render for Commit {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let author = Controls::new(style)
            .button("author", "Grace Hopper", ButtonKind::Link, |_, _, _| {});
        let about = div().child("Compiler engineer in New York");

        HoverCard::new(style, "author", "Grace Hopper")
            .build(author, about, &self.card, window, cx)
    }
}
```
