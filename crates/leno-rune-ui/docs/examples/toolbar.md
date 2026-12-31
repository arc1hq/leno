A toolbar takes one Tab stop. The arrow keys move between its controls.

```rust
use leno_rune_ui::{ButtonKind, Controls, Toolbar, theme};
use rune::El;

#[derive(Default)]
struct Editor {
    bold: bool,
    undone: usize,
}

fn tools(editor: &Editor) -> El {
    let style = theme(false);
    let ui = Controls::new(style);
    Toolbar::new(style, "tools", "Formatting")
        .toggle(ui.toggle("bold", "Bold", editor.bold,
            |s: &mut Editor, on, _| s.bold = on))
        .separator()
        .button(ui.button("undo", "Undo", ButtonKind::Ghost,
            |s: &mut Editor, _| s.undone += 1))
        .build()
}

let _ = tools(&Editor::default());
```

`group` names controls that belong together, and `vertical` stacks them.
