Store the selected key and any persistent panel state outside the active view.

```rust
use leno_rune_ui::{Orientation, TabVariant, Tabs, theme};
use rune::{El, text};

struct Editor {
    tab: String,
}

fn tabs(editor: &Editor) -> El {
    Tabs::new("editor", "Editor view")
        .orientation(Orientation::Vertical)
        .variant(TabVariant::Pill)
        .tab("write", "Write")
        .tab("preview", "Preview")
        .build(theme(false), &editor.tab,
            |key| text(if key == "write" { "Draft" } else { "Result" }),
            |s: &mut Editor, key, _| key.clone_into(&mut s.tab))
}

let _ = tabs(&Editor { tab: "write".into() });
```

Keep tab keys stable when labels change.
