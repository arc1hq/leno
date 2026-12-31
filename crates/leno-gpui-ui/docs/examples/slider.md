The model moves with the thumb. `on_commit` runs once per finished change, so save there. Name each thumb of a range.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{Slider, slider::{Model, Steps}, theme};

struct Filter {
    price: Model,
    saved: Vec<f32>,
}

impl Filter {
    fn new(cx: &App) -> Self {
        let price = Model::new("price", Steps::new(0., 500., 10.), [100., 300.], cx);
        Self { price, saved: Vec::new() }
    }
}

impl Render for Filter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Slider::new(theme(false), "Price")
            .thumbs(["Minimum", "Maximum"])
            .value_text(|value| format!("${value}"))
            .on_commit(cx.listener(|filter, values: &[f32], _, cx| {
                filter.saved = values.to_vec();
                cx.notify();
            }))
            .build(&self.price, window, cx)
    }
}
```

Use `on_change` to follow the thumb during a drag. Escape puts the values back and sends them once more, without a commit.

Call `Model::set_orientation` for a vertical slider and give its parent a height.
