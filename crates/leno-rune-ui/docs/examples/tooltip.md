Share one model between neighboring controls so the next hint opens at once.

```rust
use leno_rune::overlay;
use leno_rune_ui::{ButtonKind, Controls, Tooltip, theme, tooltip};
use rune::{Cx, El, Env, Runtime, row};

struct Editor {
    hint: tooltip::Model,
    bold: bool,
    italic: bool,
}

fn hint(editor: &mut Editor) -> &mut tooltip::Model {
    &mut editor.hint
}

fn view(editor: &Editor, _: &mut Cx<Editor>) -> El {
    let style = theme(false);
    let ui = Controls::new(style);

    let bold = ui.button("bold", "Bold", ButtonKind::Outline,
        |s: &mut Editor, _| s.bold = !s.bold);
    let italic = ui.button("italic", "Italic", ButtonKind::Outline,
        |s: &mut Editor, _| s.italic = !s.italic);

    overlay::root(row().w_full().h_full().center().gap(theme::SPACE.stack)
        .child(Tooltip::new(style, "bold", "Thicken the selection")
            .shortcut("⌘B").build(bold, &editor.hint, hint))
        .child(Tooltip::new(style, "italic", "Slant the selection")
            .shortcut("⌘I").build(italic, &editor.hint, hint)))
}

let editor = Editor { hint: tooltip::Model::new("hint"), bold: false, italic: false };
let mut app = Runtime::new(editor, view, (400.0, 200.0), Env::default());
app.poll = Some(|editor, _, tx| editor.hint.poll(tx));
app.frame(0.0);

let (x, y) = app.find("bold").unwrap();
app.pointer_move(x, y);
app.frame(0.0);
app.frame(0.6);
assert_eq!(app.state.hint.active(), Some("bold"));

let (x, y) = app.find("italic").unwrap();
app.pointer_move(x, y);
app.frame(0.0);
assert_eq!(app.state.hint.active(), Some("italic"));
```
