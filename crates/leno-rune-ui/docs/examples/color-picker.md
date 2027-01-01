Drag in the square, type any CSS color, or pick a preset. `Model::on` returns true when the color settles.

```rust
use leno_rune_ui::{ColorPicker, color_picker::{Color, Model}, theme};
use rune::{Cx, El, Env, Runtime};

struct Fill {
    picker: Model,
    saved: Color,
}

const BLUE: u32 = 0x3b82f6;

fn view(fill: &Fill, _: &mut Cx<Fill>) -> El {
    ColorPicker::new(theme(false), "Fill color")
        .opacity(true)
        .swatches(&[
            ("Red", Color::packed(0xef4444)),
            ("Green", Color::packed(0x22c55e)),
            ("Blue", Color::packed(BLUE)),
        ])
        .build(&fill.picker, |s: &mut Fill| &mut s.picker, |s, event, tx| {
            if s.picker.on(event, tx) {
                s.saved = s.picker.color();
            }
        })
}

let blue = Color::packed(BLUE);
let fill = Fill { picker: Model::new("fill", blue), saved: blue };
let mut app = Runtime::new(fill, view, (240.0, 320.0), Env::default());
app.frame(0.0);
app.click("fill-swatch-0");
assert_eq!(app.state.saved, Color::packed(0xef4444));
```

Call `Model::set` after `on` to refuse or adjust a color, even during a drag. `Model::with_format` writes the text as `rgb()`, `hsl()` or `oklch()`. For a button that opens the picker, put it in the content of a popover. Escape first puts back a drag or a typed text, and then closes the popover.
