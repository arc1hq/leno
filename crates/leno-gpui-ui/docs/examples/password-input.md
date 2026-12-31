The view keeps the editor and whether the password shows. Showing it keeps focus and the caret in place.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{PasswordInput, password_input::Editor, theme};

struct SignIn {
    password: Entity<Editor>,
    shown: bool,
}

impl SignIn {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self { password: cx.new(|cx| Editor::new("", window, cx)), shown: false }
    }
}

impl Render for SignIn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        PasswordInput::new("password", "Password")
            .description("Use at least 12 characters.")
            .build(
                theme(false), &self.password, self.shown,
                cx.listener(|view, shown: &bool, _, cx| {
                    view.shown = *shown;
                    cx.notify();
                }), window, cx)
    }
}
```

A hidden password can’t be copied or cut, and assistive technology reads bullets.
