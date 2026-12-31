Read the word count from app state each time the dialog renders.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Panel, dialog, panel::Popup, theme};
use rune::{col, text, El};

struct Document {
    details: Popup,
    words: usize,
}

fn view(document: &Document) -> El {
    let details = Panel::new(
        theme(false),
        "Details",
        "Document details",
        "Statistics for the current draft.",
        "Done",
    )
    .content(text(format!("{} words", document.words)))
    .dialog(&document.details, |s: &mut Document| &mut s.details);

    overlay::root(col().w_full().h_full().center().child(details))
}

let document = Document { details: dialog("details"), words: 380 };
let _ = view(&document);
```
