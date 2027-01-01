Keep one model per carousel. The app owns the page: `on_turn` asks for one, after a drag, a swipe on a trackpad, a key or a button.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{Carousel, carousel::{Model, Pages}, theme};

const PLACES: [&str; 5] = ["Lisbon", "Kyoto", "Oslo", "Lima", "Hanoi"];

struct Trips {
    places: Model,
    page: usize,
}

impl Trips {
    fn new(cx: &App) -> Self {
        Self { places: Model::new(cx), page: 0 }
    }
}

impl Render for Trips {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let turn = cx.listener(|trips, page: &usize, _, cx| {
            trips.page = *page;
            cx.notify();
        });
        let slide = |at: usize, _: &mut Window, _: &mut App| {
            div().h(px(160.)).flex().items_center().justify_center()
                .rounded(px(style.radii.xl)).bg(style.soft).child(PLACES[at])
                .into_any_element()
        };
        Carousel::new(style, "Places", Pages::new(PLACES.len()).view(2), self.page)
            .build("places", &self.places, slide, turn, window, cx)
    }
}
```

A page is as many slides as fit in the view. `Pages::looping` goes on past both ends. Slides out of view take no focus, and the tallest slide sets the height.

`autoplay` turns the page by itself and adds a button that stops it. It waits under the pointer and while the window is in the background, and stops when someone turns a page or moves in with the keyboard. With reduced motion it starts only from its button.
