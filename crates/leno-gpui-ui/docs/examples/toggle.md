Keep the name the same in both states. The button reports whether it is pressed.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Controls, theme};

struct Player {
    muted: bool,
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Controls::new(theme(false)).toggle(
            "mute",
            "Mute",
            self.muted,
            cx.listener(|player, muted: &bool, _, cx| {
                player.muted = *muted;
                cx.notify();
            }),
        )
    }
}
```

### Group

`Model::multiple` lets any number stay pressed. `Model::single` allows one.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{ToggleGroup, theme, toggle::{Input, Model}};

struct Toolbar {
    // Start with `Model::multiple(vec!["bold".into()])`.
    formats: Model,
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ToggleGroup::new(theme(false), "formats", "Text format")
            .item("bold", "Bold")
            .item("italic", "Italic")
            .build(
                &self.formats,
                cx.listener(|view, key: &str, _, cx| {
                    view.formats.on(Input::Press(key.to_owned()));
                    cx.notify();
                }),
            )
    }
}
```
