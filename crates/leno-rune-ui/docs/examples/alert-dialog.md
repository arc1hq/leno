Clear the draft only in the confirmation callback.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Panel, alert_dialog, panel::Popup, theme};
use rune::{col, El};

struct Editor {
    confirm: Popup,
    draft: String,
}

fn view(editor: &Editor) -> El {
    let confirm = Panel::new(
        theme(false),
        "Clear draft",
        "Clear this draft?",
        "All unsaved text will be lost.",
        "Cancel",
    )
    .disabled(editor.draft.is_empty())
    .alert_dialog(
        &editor.confirm,
        |s: &mut Editor| &mut s.confirm,
        "confirm-clear",
        "Clear",
        |s, _| s.draft.clear(),
    );

    overlay::root(col().w_full().h_full().center().child(confirm))
}

let editor = Editor {
    confirm: alert_dialog("clear-draft"),
    draft: "Meeting notes".into(),
};
let _ = view(&editor);
```
