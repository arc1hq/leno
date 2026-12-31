Leave the label out when text beside the spinner says the same thing.

```rust
use gpui::{AnyElement, div, prelude::*};
use leno_gpui_ui::{Spinner, theme};

fn inbox(messages: Option<&[String]>) -> AnyElement {
    match messages {
        None => Spinner::new(theme(false))
            .size(24.)
            .label("Loading messages")
            .build("inbox-busy")
            .into_any_element(),
        Some(messages) => div().children(messages.to_vec()).into_any_element(),
    }
}
```
