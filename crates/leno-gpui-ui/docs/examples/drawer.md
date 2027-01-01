A drawer opens from a `Popup::dialog`. Dragging its handle or header toward the edge closes it.

```rust
use gpui::{App, Context, Window, div, prelude::*};
use leno_gpui_ui::{Drawer, drawer::{Popup, Side}, theme};

struct Files {
    filters: Popup,
}

impl Files {
    fn new(cx: &App) -> Self {
        Self { filters: Popup::dialog("filters", cx) }
    }
}

impl Render for Files {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Drawer::new(theme(false), "Filters", "Filter files",
            "Choose the types to show.", "Done")
            .side(Side::Right)
            .content(div().child("Documents"))
            .build(&self.filters, window, cx)
    }
}
```

With `Snaps` a drawer rests at several sizes. People drag it, flick it, or focus the handle and use the arrow keys, Home and End. Up to `modal_above`, the page behind stays usable.

```rust
use gpui::{App, Context, Window, div, prelude::*};
use leno_gpui_ui::{Drawer, drawer::{Popup, SnapPoint, Snaps}, theme};

struct Map {
    places: Popup,
    large: bool,
}

impl Map {
    fn new(cx: &App) -> Self {
        Self { places: Popup::dialog("places", cx), large: false }
    }
}

impl Render for Map {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let peek = SnapPoint::Points(140.);
        let half = SnapPoint::Fraction(0.5);
        let full = SnapPoint::Fraction(1.);
        let view = cx.weak_entity();
        let snaps = Snaps::new([peek, half, full])
            .modal_above(half)
            .on_change(move |point, _, cx| {
                // The view may be gone by now.
                view.update(cx, |map, cx| {
                    map.large = point == full;
                    cx.notify();
                })
                .ok();
            });
        Drawer::new(theme(false), "Places", "Places nearby",
            "Sorted by distance.", "Done")
            .snaps(snaps)
            .content(div().child("Harbor"))
            .build(&self.places, window, cx)
    }
}
```
