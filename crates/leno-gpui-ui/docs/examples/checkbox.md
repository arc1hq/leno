```rust
use gpui::{Context, Window, div, prelude::*, px};
use leno_gpui_ui::{CheckboxGroup, Controls, theme};

#[derive(Default)]
struct Files {
    selection: CheckboxGroup<&'static str>,
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Controls::new(theme(false));
        let keys = ["Documents", "Images", "Videos"];
        let all = ui.checkbox(
            "all", "Select all", self.selection.parent(&keys),
            cx.listener(move |form, _, _, cx| {
                form.selection.press_parent(&keys, &[]);
                cx.notify();
            }),
        );
        let options = keys.into_iter().map(|key| {
            ui.checkbox(
                key, key, self.selection.is_checked(&key),
                cx.listener(move |form, _, _, cx| {
                    form.selection.press(&key);
                    cx.notify();
                }),
            )
        });
        div().flex().flex_col().gap(px(8.)).child(all).children(options)
    }
}
```
