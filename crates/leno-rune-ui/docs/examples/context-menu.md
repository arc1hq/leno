The menu opens at the pointer. The area takes a Tab stop, so that Shift-F10 and the Menu key open it from the keyboard. A finger opens it with a long press.

```rust
use leno_rune::overlay;
use leno_rune_ui::{ContextMenu, dropdown, dropdown::{Dropdown, Row}, label, theme};
use rune::{Cx, El, Env, Runtime, col};

struct Editor {
    actions: Dropdown,
    ran: Option<usize>,
}

fn view(editor: &Editor, _: &mut Cx<Editor>) -> El {
    let style = theme(false);
    let page = col().size(260.0, 140.0).center()
        .child(label("Right-click here", theme::TYPE.body, style.muted));
    let page = ContextMenu::new(style, "Page")
        .shortcut("Copy", "⌘C")
        .danger("Delete")
        .build(page, &editor.actions, |s: &mut Editor| &mut s.actions,
            |s, path, _| s.ran = path.first().copied());
    overlay::root(col().w_full().h_full().child(page))
}

let editor = Editor {
    actions: dropdown("page", vec![Row::item("Copy"), Row::item("Delete")]),
    ran: None,
};
let mut app = Runtime::new(editor, view, (400.0, 300.0), Env::default());
app.frame(0.0);
app.pointer_move(40.0, 40.0);
app.secondary_down(40.0, 40.0);
app.secondary_up(40.0, 40.0);
app.frame(0.0);
app.click("page:item:0:0");
assert_eq!(app.state.ran, Some(0));
```

`shortcut` shows the keys of a command. Bind them in your own key handler.
