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

### Options from a server

An `AsyncOptions` loads what someone types, and the next page as the end of the list comes near. Hand it to `set_source` and draw the rows it holds.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui::async_options::{AsyncOptions, Options, Page};
use leno_gpui_ui::{Combobox, combobox::{Item, Model, Row}, theme};

async fn search(query: String, page: usize) -> Result<Page<String>, String> {
    Ok(Page { items: vec![format!("{query} {page}")], has_more: page < 3 })
}

struct Issue {
    people: Entity<AsyncOptions<String, String>>,
    owner: Entity<Model>,
}

impl Issue {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let people = cx.new(|cx| AsyncOptions::new(Options::default(), cx, |ask, _| {
            search(ask.query, ask.page)
        }));
        let owner = cx.new(|cx| {
            let mut owner = Model::single(None, window, cx);
            owner.set_source(&people);
            owner
        });
        Self { people, owner }
    }
}

impl Render for Issue {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = self.people.read(cx).state().items.clone();
        let rows: Vec<_> = names
            .iter()
            .map(|name| Row::Item(Item::new(name.clone(), name)))
            .collect();
        Combobox::new("owner", "Owner")
            .loading("Loading people")
            .failed("Could not load people", "Try again")
            .results(|count| format!("{count} people found").into())
            .build(theme(false), &self.owner, &rows, window, cx)
    }
}
```

`loading` appears only when an answer takes a while. To load rows yourself, call `set_matching(Matching::External)` on the model instead. The list then shows the rows as you pass them.
