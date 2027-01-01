The app keeps the items. `Model::on` returns the new order of each drop, and the items go back unless the next view has it.

```rust
use leno_rune_ui::{Sortable, label, theme, sortable::{Item, Model, sort_to}};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Queue {
    tasks: Vec<Item>,
    order: Model,
}

fn view(queue: &Queue, _: &mut Cx<Queue>) -> El {
    let t = theme(false);
    let list = Sortable::new(t, "queue", "Queue").build(
        &queue.tasks,
        &queue.order,
        |row| {
            let text = format!("{}. {}", row.index + 1, row.item.label);
            label(text, t.control().font, t.ink)
        },
        |s: &mut Queue, event, tx| {
            if let Some(change) = s.order.on(event, tx) {
                sort_to(&mut s.tasks, &change.value, |task| &task.key);
            }
        },
    );
    col().w(280.0).child(list)
}

let tasks = ["Draft", "Review", "Publish"];
let queue = Queue {
    tasks: tasks.map(|name| Item::new(name, name)).into(),
    order: Model::new(),
};
let mut app = Runtime::new(queue, view, (280.0, 200.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Text(" ".into()), Key::Down, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
assert_eq!(app.state.tasks[1].key, "Draft");
```

An item holds any content. Give it the same size while it moves. `orientation` lays the items out in a row or a grid, and `handle(false)` lets people drag them by any part that is not a control. Pass the selected keys to `group` to move them together. To refuse a drop, call `on_with` instead of `on`.
