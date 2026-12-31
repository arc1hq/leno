Leave the label out when text beside the spinner says the same thing.

```rust
use leno_rune_ui::{Spinner, label, theme};
use rune::{El, row};

fn inbox(messages: Option<&[String]>) -> El {
    let style = theme(false);
    let font = style.control().font;
    match messages {
        None => Spinner::new(style).size(24.0).label("Loading messages").build("inbox-busy"),
        Some(messages) => row().children(
            messages.iter().map(|message| label(message, font, style.ink)),
        ),
    }
}

let _ = [inbox(None), inbox(Some(&["Hello".into()]))];
```
