The text is the value, and the rows only suggest. Nothing is highlighted until someone presses an arrow key, so Return keeps what they typed.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{Autocomplete, autocomplete::{Event, Item, Model, Row}, theme};

struct Profile {
    city: Entity<Model>,
    saved: String,
}

impl Profile {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let city = cx.new(|cx| Model::free_text("", window, cx));
        cx.subscribe(&city, |view, city, event: &Event, cx| {
            if *event == Event::Commit {
                view.saved = city.read(cx).text().to_owned();
                cx.notify();
            }
        }).detach();
        Self { city, saved: String::new() }
    }
}

impl Render for Profile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = ["Dhaka", "Lisbon", "Osaka"]
            .map(|city| Row::Item(Item::new(city.to_owned(), city)));
        Autocomplete::new("city", "City")
            .placeholder("Start typing")
            .build(theme(false), &self.city, &rows, window, cx)
    }
}
```

The list stays closed without matches. Set `empty` to show a message instead.

To load suggestions from a server, see Combobox. Hand an `AsyncOptions` to the model's `set_source`, and set `loading` and `failed` the same way.
