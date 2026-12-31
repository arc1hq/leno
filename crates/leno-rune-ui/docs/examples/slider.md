`Model::on` moves the values as the thumb moves and returns `true` once per finished change. Save then. Name each thumb of a range.

```rust
use leno_rune_ui::{Slider, slider::{Event, Model, Steps}, theme};
use rune::{Cx, El, Env, Key, Runtime, Tx, col};

struct Filter {
    price: Model,
    saved: Vec<f32>,
}

fn change(filter: &mut Filter, event: Event, tx: &mut Tx) {
    if filter.price.on(event, tx) {
        filter.saved = filter.price.values.clone();
    }
}

fn view(filter: &Filter, _: &mut Cx<Filter>) -> El {
    col().w_full().padding(20.0).child(
        Slider::new(theme(false), "Price")
            .thumbs(&["Minimum", "Maximum"])
            .value_text(&|value| format!("${value}"))
            .build(&filter.price, change),
    )
}

let price = Model::new("price", Steps::new(0.0, 500.0, 10.0), [100.0, 300.0]);
let filter = Filter { price, saved: Vec::new() };
let mut app = Runtime::new(filter, view, (300.0, 80.0), Env::default());
app.frame(0.0);

app.key(Key::Tab.into());
app.frame(0.0);
app.key(Key::Right.into());
app.frame(0.0);
assert_eq!(app.state.saved, [110.0, 300.0]);
```

Set `orientation` on the model for a vertical slider and give its parent a height.
