Store the proposed boolean to apply the change.

```rust
use leno_rune_ui::{Controls, theme};
use rune::El;

struct Settings {
    auto_save: bool,
}

fn view(settings: &Settings) -> El {
    Controls::new(theme(false)).switch(
        "auto-save",
        "Auto-save",
        settings.auto_save,
        |settings: &mut Settings, on, _| settings.auto_save = on,
    )
}

let _ = view(&Settings { auto_save: true });
```
