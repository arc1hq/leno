Drag in the square, type any CSS color, or pick a preset. `Change` arrives while the color moves and `Commit` when it settles.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{ColorPicker, color_picker::{Color, Event, Model}, theme};

struct Fill {
    picker: Entity<Model>,
    saved: Color,
}

impl Fill {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let blue = Color::packed(0x3b82f6);
        let picker = cx.new(|cx| Model::new("fill", blue, window, cx));
        cx.subscribe(&picker, |view, picker, event: &Event, cx| {
            if *event == Event::Commit {
                view.saved = picker.read(cx).color();
            }
            cx.notify();
        }).detach();
        Self { picker, saved: blue }
    }
}

impl Render for Fill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ColorPicker::new(theme(false), "Fill color")
            .opacity(true)
            .swatches([
                ("Red", Color::packed(0xef4444)),
                ("Green", Color::packed(0x22c55e)),
                ("Blue", Color::packed(0x3b82f6)),
            ])
            .build(&self.picker, window, cx)
    }
}
```

Call `Model::set` from the handler to refuse or adjust a color, even during a drag. For a button that opens the picker, put it in the content of a popover. Escape first puts back a drag or a typed text, and then closes the popover.
