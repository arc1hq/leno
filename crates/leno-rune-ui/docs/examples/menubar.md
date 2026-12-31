Pass the rows on every render, with the checks as they stand in app state. The handler receives the index of the menu and the path through its rows.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Menubar, menubar::{Model, Row}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Editor {
    menus: Model,
    sidebar: bool,
}

fn view(editor: &Editor, _: &mut Cx<Editor>) -> El {
    let share = vec![Row::item("Copy link"), Row::item("Email")];
    let bar = Menubar::new(theme(false), "menus", "Editor")
        .menu("File", vec![Row::item("New"), Row::submenu("Share", share)])
        .menu("View", vec![Row::checkbox("Sidebar", editor.sidebar)])
        .shortcut("New", "⌘N")
        .build(&editor.menus, |s: &mut Editor| &mut s.menus,
            |s, menu, _, _| {
                if menu == 1 {
                    s.sidebar = !s.sidebar;
                }
            });
    overlay::root(col().w_full().h_full().child(bar))
}

let editor = Editor { menus: Model::new("menus"), sidebar: true };
let mut app = Runtime::new(editor, view, (400.0, 300.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Right, Key::Down, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
assert!(!app.state.sidebar);
```

For a bar that reads from right to left, set the direction on the view and use `Model::new("menus").rtl(true)`.
