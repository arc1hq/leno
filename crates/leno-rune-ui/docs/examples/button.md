```rust
use leno_rune_ui::{ButtonKind, Controls, theme};
use rune::El;

fn next() -> El {
    Controls::new(theme(false)).button(
        "continue", "Continue", ButtonKind::Primary,
        |continued: &mut bool, _| *continued = true,
    )
}
```

### With other controls

Use one `Controls` per density. A switch reports the value it would take, and the app decides whether to keep it.

```rust
use leno_rune_ui::{ButtonKind, Controls, theme};
use rune::{El, col};

#[derive(Default)]
struct Settings { sync: bool, pending: bool }

fn view(state: &Settings) -> El {
    let controls = Controls::new(theme(false));
    col().items_start().gap(8.0)
        .child(controls.switch("sync", "Sync files", state.sync, |s: &mut Settings, on, _| {
            s.sync = on;
        }))
        .child(controls.disabled(state.pending).button(
            "save", "Save", ButtonKind::Primary,
            |s: &mut Settings, _| s.pending = true,
        ))
}

let _ = view(&Settings::default());
```

### Size and loading

`Busy` replaces the label and icon with a spinner while retaining the button’s width, accessible name and tab stop. The handler resumes when the status returns to `Enabled`.

```rust
use leno_rune_ui::{ButtonKind, ButtonSize, Controls, Status, icons, theme};
use rune::El;

fn save(pending: bool) -> El {
    let status = if pending { Status::Busy } else { Status::Enabled };
    Controls::new(theme(false))
        .button_size(ButtonSize::Sm)
        .status(status)
        .button_with_trailing_icon(
            "save", "Save", ButtonKind::Secondary, &icons::CHECK,
            |pending: &mut bool, _| *pending = true,
        )
}
```
