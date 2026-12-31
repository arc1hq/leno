Derive each `selected` flag from one stored value.

```rust
use leno_rune_ui::{Controls, radio_group, theme};
use rune::El;

struct Settings {
    appearance: &'static str,
}

fn view(settings: &Settings) -> El {
    let controls = Controls::new(theme(false));
    let options = ["System", "Light", "Dark"].map(|appearance| {
        controls.radio(
            appearance,
            appearance,
            settings.appearance == appearance,
            move |settings: &mut Settings, _| settings.appearance = appearance,
        )
    });
    radio_group("Appearance", options)
}

let _ = view(&Settings { appearance: "System" });
```
