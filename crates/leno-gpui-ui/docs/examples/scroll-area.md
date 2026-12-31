Give the area’s parent a size and keep one model per area.

```rust
use gpui::{Context, Window, div, prelude::*, px};
use leno_gpui_ui::{ScrollArea, scroll_area::Model, theme};

struct Cities {
    names: Vec<String>,
    // Create it once with `Model::new("cities", cx)`.
    area: Model,
}

impl Render for Cities {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = div().p(px(12.)).children(self.names.clone());
        div().w(px(220.)).h(px(180.)).child(
            ScrollArea::new(theme(false))
                .label("Cities")
                .build(&self.area, rows, window, cx),
        )
    }
}
```

### On another background

The edges fade into the theme’s `bg`. Inside a card, pass its color and its inner corner radius.

```rust
use gpui::{App, IntoElement, Window, div, prelude::*, px};
use leno_gpui_ui::{ScrollArea, scroll_area::{Axis, Model}, theme};

fn map(area: &Model, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let style = theme(false);
    let map = div().w(px(1200.)).h(px(900.));
    let area = ScrollArea::new(style)
        .axis(Axis::Both)
        .label("Map")
        .fade_into(style.surface)
        .radius(style.radii.lg)
        .build(area, map, window, cx);
    div()
        .size(px(300.))
        .rounded(px(style.radii.lg))
        .bg(style.surface)
        .child(area)
}
```
