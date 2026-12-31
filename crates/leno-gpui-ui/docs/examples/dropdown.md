```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{dropdown::{Dropdown, Menu, Row, Selection}, theme};

struct Tools {
    menu: Dropdown,
    exported: bool,
}

impl Tools {
    fn new(cx: &App) -> Self {
        let rows = vec![Row::checkbox("Show grid", true), Row::item("Export")];
        Self { menu: Dropdown::new("tools", rows, cx), exported: false }
    }
}

impl Render for Tools {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Menu::new(theme(false), "Tools").build(&self.menu,
            cx.listener(|view, choice: &Selection, _, cx| {
                if choice.path == [1] {
                    view.exported = true;
                    cx.notify();
                }
            }), window, cx)
    }
}
```
