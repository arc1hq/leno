Share one model between neighboring controls so the next hint opens at once.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{ButtonKind, Controls, Tooltip, theme, tooltip};

struct Editor {
    hint: tooltip::Model,
    bold: bool,
    italic: bool,
}

impl Editor {
    fn new(cx: &App) -> Self {
        Self { hint: tooltip::Model::new("hint", cx), bold: false, italic: false }
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let controls = Controls::new(style);

        let bold = controls.button("bold", "Bold", ButtonKind::Outline,
            cx.listener(|editor, _, _, _| editor.bold = !editor.bold));
        let italic = controls.button("italic", "Italic", ButtonKind::Outline,
            cx.listener(|editor, _, _, _| editor.italic = !editor.italic));

        div().flex().gap(px(8.))
            .child(Tooltip::new(style, "bold", "Thicken the selection")
                .shortcut("⌘B").build(bold, &self.hint, window, cx))
            .child(Tooltip::new(style, "italic", "Slant the selection")
                .shortcut("⌘I").build(italic, &self.hint, window, cx))
    }
}
```
