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
