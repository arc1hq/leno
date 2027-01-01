Dragging the handle or the heading toward the edge closes the drawer. Escape and a press outside close it too, and focus returns to the trigger.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Drawer, drawer::{self, Model, Side}, label, theme};
use rune::{Cx, El, Env, Runtime, col};

struct Files {
    filters: Model,
}

fn view(files: &Files, _: &mut Cx<Files>) -> El {
    let style = theme(false);
    let drawer = Drawer::new(style, "Filters", "Filter files",
        "Choose the types to show.", "Done")
        .side(Side::Right)
        .content(label("Documents", theme::TYPE.body, style.ink))
        .build(&files.filters, |s: &mut Files| &mut s.filters);
    overlay::root(col().w_full().h_full().items_start().child(drawer))
}

let files = Files { filters: drawer::model("filters") };
let mut app = Runtime::new(files, view, (640.0, 480.0), Env::default());
app.frame(0.0);
app.click("filters-trigger");
app.frame(0.0);
assert!(app.state.filters.is_open());
```

`action` adds a button beside the close button. `Model::set_dismissible(false)` keeps the drawer open until your code closes it.

With `Snaps` a drawer rests at several sizes. People drag it, flick it, or focus the handle and use the arrow keys, Home and End. Up to `modal_above`, the page behind stays usable.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Drawer, drawer::{self, SnapPoint, Snaps}, theme};
use rune::{Cx, El, text};

struct Map {
    places: drawer::Model,
    large: bool,
}

fn view(map: &Map, _: &mut Cx<Map>) -> El {
    let peek = SnapPoint::Points(140.0);
    let half = SnapPoint::Fraction(0.5);
    let full = SnapPoint::Fraction(1.0);
    let snaps = Snaps::new([peek, half, full])
        .modal_above(half)
        .on_change(move |map: &mut Map, point, _| map.large = point == full);
    overlay::root(
        Drawer::new(theme(false), "Places", "Places nearby",
            "Sorted by distance.", "Done")
            .snaps(snaps)
            .content(text("Harbor"))
            .build(&map.places, |map: &mut Map| &mut map.places),
    )
}
```
