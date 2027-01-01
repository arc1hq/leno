The app keeps the items. Each drop calls the handler with the new order, and the items go back unless the next render has it.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{Sortable, theme, sortable::{Change, Handler, Item, Model, sort_to}};

struct Queue {
    order: Model,
    tasks: Vec<Item>,
}

impl Queue {
    fn new(cx: &App) -> Self {
        let tasks = ["Draft", "Review", "Publish"];
        Self { order: Model::new(cx), tasks: tasks.map(|name| Item::new(name, name)).into() }
    }
}

impl Render for Queue {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_move = Handler::new(cx.listener(|view, change: &Change, _, cx| {
            sort_to(&mut view.tasks, &change.value, |task| &task.key);
            cx.notify();
        }));
        let list = Sortable::new(theme(false), "queue", "Queue").build(
            &self.tasks,
            &self.order,
            |row, _, _| div().child(format!("{}. {}", row.index + 1, row.item.label)),
            on_move,
            window,
            cx,
        );

        div().w(px(280.)).child(list)
    }
}
```

An item holds any content. Give it the same size while it moves. `orientation` lays the items out in a row or a grid, and `handle(false)` lets a mouse drag them by any part. Pass the selected keys to `group` to move them together. To refuse a drop, add `accept` to the handler.
