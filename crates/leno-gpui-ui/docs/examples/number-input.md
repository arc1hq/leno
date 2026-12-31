The model holds the value. Text settles into the limits on Return and when focus leaves, so subscribe to `Event` rather than to each keystroke.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{NumberInput, number_input::{Event, Model, Number}, theme};

struct Booking {
    guests: Entity<Model>,
    saved: Option<f64>,
}

impl Booking {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let guests = cx.new(|cx| Model::new(Some(2.), window, cx));
        cx.subscribe(&guests, |view, guests, event: &Event, cx| {
            if *event == Event::Change {
                view.saved = guests.read(cx).value();
                cx.notify();
            }
        }).detach();
        Self { guests, saved: Some(2.) }
    }
}

impl Render for Booking {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        NumberInput::new("guests", "Guests")
            .number(Number::new().range(1., 12.))
            .build(theme(false), &self.guests, window, cx)
    }
}
```

An empty field has no value. `Number` also sets the step, the decimals and commas between thousands. Up and Down step once. Shift with an arrow, Page Up and Page Down take larger steps.
