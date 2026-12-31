Pass the area as an element with an ID. A right click or a long press opens the menu there. With focus on the area, so do Shift+F10 and the menu key.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{ContextMenu, context_menu::{Dropdown, Row, Selection}, theme};

struct Clip {
    menu: Dropdown,
    deleted: bool,
}

impl Clip {
    fn new(cx: &App) -> Self {
        let rows = vec![Row::item("Copy"), Row::separator(), Row::item("Delete")];
        Self { menu: Dropdown::new("clip-menu", rows, cx), deleted: false }
    }
}

impl Render for Clip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let area = div().id("clip").w(px(240.)).h(px(120.))
            .child(if self.deleted { "Empty" } else { "Interview.mov" });

        ContextMenu::new(theme(false), "Clip")
            .shortcut("Copy", "⌘C")
            .danger("Delete")
            .build(area, &self.menu, cx.listener(|view, choice: &Selection, _, cx| {
                if choice.path == [2] {
                    view.deleted = true;
                    cx.notify();
                }
            }), window, cx)
    }
}
```
