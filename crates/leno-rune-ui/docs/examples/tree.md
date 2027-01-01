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

## Move rows

Use `build_reorder` to let people drag rows between and into branches, or move them with the keyboard. Space then picks up a row, and Enter still selects it. `Model::on_move` returns the key, its new parent and place, and every item after the move.

```rust
use leno_rune_ui::{Tree, theme, tree::{Item, Model, tree_from_paths}};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Outline {
    items: Vec<Item>,
    model: Model,
}

fn view(outline: &Outline, _: &mut Cx<Outline>) -> El {
    let tree = Tree::new(theme(false), "outline", "Outline").build_reorder(
        &outline.items,
        &outline.model,
        |s: &mut Outline, event, tx| {
            s.model.on("outline", event, &s.items, tx);
        },
        |s: &mut Outline, event, tx| {
            let within = |moved: &leno_rune_ui::tree::Moved| moved.parent.is_some();
            if let Some(moved) = s.model.on_move_with(event, within, &s.items, tx) {
                s.items = moved.items;
            }
        },
    );
    leno_rune::overlay::root(col().w(240.0).child(tree))
}

let outline = Outline {
    items: tree_from_paths(&["guide/start.md", "guide/keys.md", "notes/ideas.md"]),
    model: Model::new().opened(["guide"]),
};
let mut app = Runtime::new(outline, view, (240.0, 300.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Down, Key::Text(" ".into()), Key::Down, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
let guide = app.state.items[0].children.as_deref().unwrap_or_default();
assert_eq!(guide[1].value, "guide/start.md");
```

Only branches hold other rows. `deepest` limits the levels. A closed branch opens when a drag rests on it. The name of the dragged row floats in the overlay, so wrap the page in `overlay::root`.
