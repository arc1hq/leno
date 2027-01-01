The model holds the open branches and the selected key. The handler receives the key of each row that is selected.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{Tree, theme, tree::{Model, files, tree_from_paths}};

struct Project {
    files: Model,
    shown: String,
}

impl Project {
    fn new(cx: &App) -> Self {
        let files = Model::new(cx).opened(["src"]).selected("src/main.rs");
        Self { files, shown: "src/main.rs".into() }
    }
}

impl Render for Project {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = tree_from_paths(&["src/main.rs", "src/theme.rs", "README.md"]);
        let tree = Tree::new(theme(false), "files", "Files")
            .icon(files)
            .build(&items, &self.files, cx.listener(|view, key: &str, _, cx| {
                view.shown = key.into();
                cx.notify();
            }), window, cx);

        div().w(px(240.)).child(tree)
    }
}
```

`files` draws folders and files. Pass your own function to `icon` for other glyphs. Items that are not paths come from `Item::new`. Set `children` to make one a branch.

## Move rows

Add `reorder` to let people drag rows between and into branches, or move them with the keyboard. Space then picks up a row, and Enter still selects it. The handler receives the key, its new parent and place, and every item after the move.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{Tree, theme, tree::{Handler, Item, Model, Moved, tree_from_paths}};

struct Outline {
    model: Model,
    items: Vec<Item>,
}

impl Outline {
    fn new(cx: &App) -> Self {
        let items = tree_from_paths(&["guide/start.md", "guide/keys.md", "notes/ideas.md"]);
        Self { model: Model::new(cx).opened(["guide"]), items }
    }
}

impl Render for Outline {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_move = Handler::new(cx.listener(|view, change: &Moved, _, cx| {
            view.items.clone_from(&change.items);
            cx.notify();
        }));
        Tree::new(theme(false), "outline", "Outline")
            .reorder(on_move.accept(|change, _| change.parent.is_some()))
            .build(&self.items, &self.model, |_, _, _| {}, window, cx)
    }
}
```

Only branches hold other rows. `deepest` limits the levels. A closed branch opens when a drag rests on it.
