Give the area’s parent a size and keep one model per area.

```rust
use leno_rune_ui::{ScrollArea, label, scroll_area::Model, theme};
use rune::{Cx, El, Env, Runtime, col};

#[derive(Default)]
struct App { cities: Vec<String>, area: Model }

fn view(app: &App, _: &mut Cx<App>) -> El {
    let style = theme(false);
    let font = style.control().font;
    let rows = col()
        .padding(12.0)
        .gap(8.0)
        .children(app.cities.iter().map(|city| label(city, font, style.ink)));
    col().size(220.0, 180.0).child(
        ScrollArea::new(style).label("Cities").build("cities", &app.area, rows),
    )
}

let cities = (1..=20).map(|at| format!("City {at}")).collect();
let mut app = Runtime::new(App { cities, ..App::default() }, view, (220.0, 180.0), Env::default());
app.frame(0.0);
app.frame(0.0);
assert!(app.presented("cities-bar-y").is_some());
```

### Both axes

```rust
use leno_rune_ui::{ScrollArea, scroll_area::{Axis, Model}, theme};
use rune::el;

let area = Model::new();
let map = ScrollArea::new(theme(false))
    .axis(Axis::Both)
    .fade(false)
    .label("Map")
    .build("map", &area, el().size(1200.0, 900.0));
```
