```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{ButtonKind, Controls, theme};

#[derive(Default)]
struct Form { continued: bool }

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Controls::new(theme(false)).button(
            "continue", "Continue", ButtonKind::Primary,
            cx.listener(|form, _, _, cx| {
                form.continued = true;
                cx.notify();
            }),
        )
    }
}
```

### Trailing icon and loading

`ButtonSize` overrides density for buttons. A busy button keeps its width and keyboard focus while suppressing activation. The application clears the busy state when work completes.

```rust
use gpui::{Context, Window, div, prelude::*};
use leno_gpui_ui::{ButtonKind, ButtonSize, Controls, Status, theme};

#[derive(Default)]
struct Export { saving: bool }

impl Render for Export {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = if self.saving { Status::Busy } else { Status::Enabled };
        Controls::new(theme(false))
            .button_size(ButtonSize::Sm)
            .status(status)
            .button_with_trailing_icon(
                "export", "Export", ButtonKind::Secondary, div().child("→"),
                cx.listener(|view, _, _, cx| {
                    view.saving = true;
                    cx.notify();
                }),
            )
    }
}
```
