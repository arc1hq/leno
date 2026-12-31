Pass `None` until you know how much work there is.

```rust
use leno_rune_ui::{Progress, theme};
use rune::{Cx, El, Env, Runtime, col};

struct Export {
    written: u32,
    pages: Option<u32>,
}

fn view(export: &Export, _: &mut Cx<Export>) -> El {
    let value = export.pages.map(|_| f64::from(export.written));
    let pages = f64::from(export.pages.unwrap_or(1));
    col().w_full().padding(20.0).child(
        Progress::new(theme(false), "Exporting", value)
            .range(0.0, pages)
            .label(true)
            .format(&|written| format!("{written} of {pages}"))
            .build(),
    )
}

let export = Export { written: 0, pages: None };
let mut app = Runtime::new(export, view, (300.0, 80.0), Env::default());
app.frame(0.0);
app.update(|export, _| *export = Export { written: 3, pages: Some(12) });
app.frame(0.0);
assert!(app.elements().iter().any(|e| e.text.as_deref() == Some("3 of 12")));
```
