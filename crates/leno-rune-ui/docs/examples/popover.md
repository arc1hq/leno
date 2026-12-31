Show help without blocking the rest of the view.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Panel, panel::Popup, popover, theme};
use rune::{col, El};

struct Settings {
    help: Popup,
}

fn view(settings: &Settings) -> El {
    let help = Panel::new(
        theme(false),
        "What is sync?",
        "Sync across devices",
        "Changes appear on every device signed in to your account.",
        "Got it",
    )
    .popover(&settings.help, |s: &mut Settings| &mut s.help);

    overlay::root(col().w_full().h_full().center().child(help))
}

let settings = Settings { help: popover("sync-help") };
let _ = view(&settings);
```
