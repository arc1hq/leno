Pass the rows on every render, with the checks as they stand in the view. The handler receives the index of the menu and the path through its rows.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Menubar, menubar::{Model, Row, Selection}, theme};

struct Editor {
    menus: Model,
    sidebar: bool,
}

impl Editor {
    fn new() -> Self {
        Self { menus: Model::new("menus"), sidebar: true }
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let share = vec![Row::item("Copy link"), Row::item("Email")];

        Menubar::new(theme(false), "menus", "Editor")
            .menu("File", vec![Row::item("New"), Row::submenu("Share", share)])
            .menu("View", vec![Row::checkbox("Sidebar", self.sidebar)])
            .shortcut("New", "⌘N")
            .build(&self.menus, cx.listener(|view, choice: &Selection, _, cx| {
                if choice.menu == 1 {
                    view.sidebar = !view.sidebar;
                    cx.notify();
                }
            }), window, cx)
    }
}
```
