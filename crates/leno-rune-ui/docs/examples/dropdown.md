Store the controller across renders to preserve focus and checked rows.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Menu, dropdown, dropdown::{Dropdown, Row}, theme};
use rune::{col, El};

struct Editor {
    tools: Dropdown,
    last_action: Vec<usize>,
}

fn view(editor: &Editor) -> El {
    let menu = Menu::new(theme(false), "Tools").view(
        &editor.tools,
        |s: &mut Editor| &mut s.tools,
        |s, path, _| s.last_action = path.to_vec(),
    );
    overlay::root(col().w_full().h_full().items_start().child(menu))
}

let editor = Editor {
    tools: dropdown("tools", vec![
        Row::item("Print"),
        Row::submenu("Export", vec![Row::item("PDF"), Row::item("Text")]),
    ]),
    last_action: vec![],
};
let _ = view(&editor);
```

### Controlled choices

Checkbox and radio rows update before the callback by default. In controlled mode, accept only authorized paths.

```rust
use leno_rune_ui::{Menu, dropdown, dropdown::{Dropdown, Row}, theme};
use rune::El;

struct Settings {
    menu: Dropdown,
    can_share: bool,
}

fn sharing(settings: &Settings) -> El {
    Menu::new(theme(false), "Sharing").view(
        &settings.menu,
        |s: &mut Settings| &mut s.menu,
        |s, path, _| {
            if s.can_share {
                s.menu.accept(path);
            }
        },
    )
}

let settings = Settings {
    menu: dropdown("sharing", vec![Row::checkbox("Share link", false)]).controlled(true),
    can_share: true,
};
let _ = sharing(&settings);
```

Resolve paths to stable keys before async work. Use `replace_rows` to replace the row tree.
