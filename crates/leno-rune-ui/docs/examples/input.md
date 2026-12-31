Keep `TextEdit` in app state to preserve selection and composition across renders.

```rust
use leno_rune_ui::{Input, InputEvent, theme};
use rune::{El, TextEdit};

#[derive(Default)]
struct Form {
    name: TextEdit,
    saved: String,
}

fn name(form: &Form) -> El {
    Input::new("name", "Project name")
        .placeholder("e.g. Website redesign")
        .clear("clear-name", "Clear name")
        .build(theme(false), &form.name, |s: &mut Form| &mut s.name,
            |s, event, _| {
                if matches!(event, InputEvent::Submit) {
                    s.saved = s.name.text.trim().to_owned();
                }
            })
        .max_w(248.0)
}

let _ = name(&Form::default());
```
