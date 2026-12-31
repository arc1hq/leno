`tree_from_paths` builds folders from file paths. Pass the same items to `build` and `Model::on`.

```rust
use leno_rune_ui::{Tree, theme, tree::{Item, Model, files, tree_from_paths}};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Project {
    items: Vec<Item>,
    files: Model,
}

fn view(project: &Project, _: &mut Cx<Project>) -> El {
    let tree = Tree::new(theme(false), "files", "Files")
        .icon(&files)
        .build(&project.items, &project.files, |s: &mut Project, event, tx| {
            s.files.on("files", event, &s.items, tx);
        });
    col().w(240.0).child(tree)
}

let project = Project {
    items: tree_from_paths(&["src/main.rs", "src/theme.rs", "README.md"]),
    files: Model::new(),
};
let mut app = Runtime::new(project, view, (240.0, 300.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Right, Key::Down, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
assert_eq!(app.state.files.selection(), Some("src/main.rs"));
```

`on` returns true when the selection changes. Typing moves to the next row that starts with those letters.
