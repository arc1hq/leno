```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{OtpInput, otp_input::{Event, Model}, theme};

struct Verify {
    code: Entity<Model>,
    sent: String,
}

impl Verify {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| Model::new(window, cx));
        cx.subscribe(&code, |view, code, event: &Event, cx| {
            if *event == Event::Complete {
                view.sent = code.read(cx).value();
                cx.notify();
            }
        }).detach();
        Self { code, sent: String::new() }
    }
}

impl Render for Verify {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        OtpInput::new("code", "Verification code")
            .length(6)
            .split(3)
            .description("Enter the code from your email.")
            .build(theme(false), &self.code, window, cx)
    }
}
```

`Event::Complete` fires when the last empty slot fills. Pasting drops spaces and dashes. The whole code is one text field to assistive technology and one stop for Tab.
