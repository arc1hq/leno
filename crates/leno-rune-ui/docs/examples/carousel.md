Keep one model per carousel, and poll it so that slides move. The app owns the page: `on_turn` asks for one, after a drag, a swipe on a trackpad, a key or a button.

```rust
use leno_rune_ui::{Carousel, carousel::{Model, Pages}, label, theme};
use rune::{Cx, El, Env, Runtime, col};

const PLACES: [&str; 5] = ["Lisbon", "Kyoto", "Oslo", "Lima", "Hanoi"];

struct Trips {
    places: Model,
    page: usize,
}

fn view(trips: &Trips, cx: &mut Cx<Trips>) -> El {
    let style = theme(false);
    let pages = Pages::new(PLACES.len()).view(2);
    Carousel::new(style, "Places", pages, trips.page).build(&trips.places, cx,
        |at| col().h(160.0).center().radius(style.radii.xl).fill(style.soft)
            .child(label(PLACES[at], theme::TYPE.title, style.ink)),
        |s: &mut Trips, page, _| s.page = page)
}

let trips = Trips { places: Model::new("places"), page: 0 };
let mut app = Runtime::new(trips, view, (480.0, 260.0), Env::default());
app.poll = Some(|trips, _, tx| {
    let page = trips.places.poll(tx);
    trips.page = page.unwrap_or(trips.page);
    page.is_some()
});
app.frame(0.0);
app.click("places-next");
app.frame(0.0);
assert_eq!(app.state.page, 1);
```

A page is as many slides as fit in the view. `Pages::looping` goes on past both ends. Slides out of view take no focus, and the tallest slide sets the height.

`autoplay` turns the page by itself and adds a button that stops it. It waits under the pointer and while the window is in the background, and stops when someone turns a page or moves in with the keyboard. With reduced motion it starts only from its button.
