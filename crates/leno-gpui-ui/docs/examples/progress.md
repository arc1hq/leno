Pass `None` until you know how much work there is.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Progress, theme};

struct Export {
    written: u32,
    pages: Option<u32>,
}

impl Render for Export {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.pages.map(|_| f64::from(self.written));
        let pages = f64::from(self.pages.unwrap_or(1));

        Progress::new(theme(false), "Exporting", value)
            .range(0., pages)
            .label(true)
            .format(move |written| format!("{written} of {pages}"))
            .build("export", window, cx)
    }
}
```
