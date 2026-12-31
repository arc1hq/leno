Pass one string per key. Add a label when a symbol has no spoken name.

```rust
use leno_rune_ui::{Kbd, label, theme};
use rune::{El, row};

fn search() -> El {
    let style = theme(false);
    row()
        .center_y()
        .gap(8.0)
        .child(label("Search", style.control().font, style.ink))
        .child(Kbd::new(style, &["⌘", "K"]).label("Command K").build())
}

let _ = search();
```
