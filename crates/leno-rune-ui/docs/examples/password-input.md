Keep the text in a secure `TextEdit` and `shown` in app state. The password never reaches the clipboard, assistive technology or debug output, even while it shows.

```rust
use leno_rune_ui::{PasswordInput, theme};
use rune::{El, TextEdit};

struct SignIn {
    password: TextEdit,
    shown: bool,
}

impl Default for SignIn {
    fn default() -> Self {
        Self { password: TextEdit::default().secure(), shown: false }
    }
}

fn password(form: &SignIn) -> El {
    PasswordInput::new("password", "Password")
        .description("Use at least 12 characters.")
        .build(theme(false), &form.password, form.shown,
            |s: &mut SignIn| &mut s.password,
            |_, _event, _| {},
            |s, shown, _| s.shown = shown)
        .max_w(248.0)
}

let _ = password(&SignIn::default());
```
