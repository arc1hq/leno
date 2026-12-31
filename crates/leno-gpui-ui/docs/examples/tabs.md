```rust
use gpui::{Context, SharedString, Window, div, prelude::*};
use leno_gpui_ui::{tabs::{Orientation, TabVariant, Tabs}, theme};

struct Inspector {
    panel: SharedString,
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Tabs::new("inspector", "Inspector")
            .orientation(Orientation::Vertical)
            .variant(TabVariant::Pill)
            .tab("profile", "Profile")
            .tab("security", "Security")
            .build(
                theme(false),
                &self.panel,
                |key| div().child(if key == "profile" { "Name and photo" } else { "Password and sign-in" }),
                cx.listener(|view, key, _, cx| {
                    view.panel.clone_from(key);
                    cx.notify();
                }),
            )
    }
}
```
