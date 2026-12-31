```rust
use gpui::{Context, SharedString, Window, prelude::*};
use leno_gpui_ui::{RadioGroup, theme};

struct Appearance {
    selected: SharedString,
}

impl Render for Appearance {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        RadioGroup::new("appearance", "Appearance")
            .option("system", "System")
            .option("light", "Light")
            .option("dark", "Dark")
            .build(theme(false), &self.selected, cx.listener(|view, key, _, cx| {
                view.selected.clone_from(key);
                cx.notify();
            }))
    }
}
```
