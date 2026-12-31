Change the bar’s color when the value needs attention, and say so in the text.

```rust
use leno_rune_ui::{Meter, theme};
use rune::El;

fn storage(used: f64) -> El {
    let style = theme(false);
    let full = used > 450.0;
    let text = |used: f64| {
        let note = if full { ", almost full" } else { "" };
        format!("{used:.0} of 512 GB{note}")
    };
    Meter::new(style, "Storage", used)
        .range(0.0, 512.0)
        .label(true)
        .format(&text)
        .style_bar(&|bar| if full { bar.fill(style.warning) } else { bar })
        .build()
}

let _ = [storage(120.0), storage(498.0)];
```
