Disable each action when the history reaches its boundary.

```rust
use leno_rune_ui::{ButtonKind, Controls, theme};
use rune::El;

struct History { position: usize, len: usize }

fn view(history: &History) -> El {
    let ui = Controls::new(theme(false));
    let undo = ui.disabled(history.position == 0).button(
        "undo", "Undo", ButtonKind::Outline,
        |s: &mut History, _| s.position -= 1,
    );
    let redo = ui.disabled(history.position >= history.len).button(
        "redo", "Redo", ButtonKind::Outline,
        |s: &mut History, _| s.position += 1,
    );
    ui.button_group("Edit history", [undo, redo])
}

let _ = view(&History { position: 1, len: 2 });
```
