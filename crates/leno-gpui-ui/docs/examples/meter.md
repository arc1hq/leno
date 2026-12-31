Change the bar’s color when the value needs attention, and say so in the text.

```rust
use gpui::{App, IntoElement, Window, prelude::*};
use leno_gpui_ui::{Meter, theme};

fn storage(used: f64, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let style = theme(false);
    let full = used > 450.;
    Meter::new(style, "Storage", used)
        .range(0., 512.)
        .label(true)
        .format(move |used| {
            let note = if full { ", almost full" } else { "" };
            format!("{used:.0} of 512 GB{note}")
        })
        .style_bar(|bar| if full { bar.bg(style.warning) } else { bar })
        .build("storage", window, cx)
}
```
