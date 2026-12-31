With one choice, the arrow keys choose. With several, they move and Space chooses. The list scrolls once it passes its height.

```rust
use leno_rune_ui::{Listbox, listbox::{Item, Model, Row}, theme};
use rune::{El, row};

struct Settings {
    language: Model,
}

fn languages() -> [Row<'static, String>; 3] {
    [("en", "English", true), ("la", "Latin", false), ("es", "Spanish", true)]
        .map(|(key, label, enabled)| Row::Item(Item::new(key.into(), label).enabled(enabled)))
}

fn language(settings: &Settings) -> El {
    let list = Listbox::new("language", "Language")
        .build(theme(false), &settings.language, &languages(),
            |s: &mut Settings, event, tx| {
                s.language.on("language", event, &languages(), tx);
            });
    row().w(220.0).child(list)
}

let settings = Settings { language: Model::single(Some("en".into())) };
let _ = language(&settings);
```

Use `Model::multiple` for several choices. Shift extends the choice and Command-A or Ctrl-A takes every enabled row.
