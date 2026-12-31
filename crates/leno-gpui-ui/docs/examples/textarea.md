```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{Textarea, textarea::{Editor, InputEvent}, theme};

const LIMIT: usize = 200;

struct Feedback {
    message: Entity<Editor>,
    sent: Option<String>,
}

impl Feedback {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| Editor::multiline("", window, cx));
        cx.subscribe(&message, |view, editor, event: &InputEvent, cx| {
            let text = editor.read(cx).text();
            if *event == InputEvent::Submit && text.chars().count() <= LIMIT {
                view.sent = Some(text.to_owned());
            }
            cx.notify();
        }).detach();
        Self { message, sent: None }
    }
}

impl Render for Feedback {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.message.read(cx).text().chars().count();
        let error = if count > LIMIT { "Shorten your message to 200 characters." } else { "" };
        Textarea::new("message", "Feedback")
            .placeholder("What could work better?")
            .status(format!("{count}/{LIMIT}"))
            .description("Press Ctrl+Enter or Command+Enter to send.")
            .error(error)
            .rows(4)
            .build(theme(false), &self.message, window, cx)
    }
}
```
