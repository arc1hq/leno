Mount one `Toaster` per window, as a child of the root element. Add toasts from any handler.

```rust
use gpui::{App, Context, Window, div, prelude::*};
use leno_gpui_ui::{ButtonKind, Controls, Toast, Toaster, Toasts, theme, toast::Kind};

struct Mail {
    toasts: Toasts,
    archived: bool,
}

impl Mail {
    fn new(cx: &App) -> Self {
        Self { toasts: Toasts::new(cx), archived: false }
    }
}

impl Render for Mail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let archive = Controls::new(style).button("archive", "Archive", ButtonKind::Outline,
            cx.listener(|mail, _, _, cx| {
                mail.archived = true;
                let done = Toast::new("Archived").kind(Kind::Success).action("Undo");
                mail.toasts.add(done.id("archived"), cx);
            }));

        let toaster = Toaster::new(style)
            .on_action(cx.listener(|mail, id: &str, _, cx| {
                mail.archived = false;
                mail.toasts.close(id, cx);
            }))
            .build(&self.toasts, window, cx);

        div().size_full().child(archive).child(toaster)
    }
}
```

Timers wait during hover, keyboard focus and while the window is in the background. F6 moves focus to the front toast. Escape closes it.

For work with an outcome, keep the ID that `loading` returns and pass it to `settle`:

```rust
use gpui::App;
use leno_gpui_ui::{Toast, Toasts, toast::{Kind, Priority}};

fn finish(toasts: &Toasts, id: &str, saved: bool, cx: &mut App) {
    let outcome = if saved {
        Toast::new("Saved").kind(Kind::Success)
    } else {
        Toast::new("Could not save").kind(Kind::Error).priority(Priority::High)
    };
    toasts.settle(id, outcome, cx);
}
```
