The app keeps the messages and the files. `on_send` returns whether it takes the message, and the text clears only then.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{
    Composer, FileItem, composer::Model, file_input::{Chosen, Picked, Rules}, theme,
    token_input::TokenText,
};

struct Chat {
    composer: Model,
    files: Vec<Picked>,
    sent: Vec<String>,
    answering: bool,
}

impl Chat {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = Model::new(window, cx);
        Self { composer, files: Vec::new(), sent: Vec::new(), answering: false }
    }

    fn send(&mut self, message: &TokenText) -> bool {
        self.sent.push(message.encode());
        self.files.clear();
        self.answering = true;
        true
    }
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.iter().enumerate().map(|(at, file)| {
            FileItem::new(at.to_string(), file.name.clone()).size(file.size)
        });
        let choose = cx.listener(|chat, chosen: &Chosen, _, cx| {
            chat.files.extend(chosen.files.iter().cloned());
            cx.notify();
        });
        let chat = cx.weak_entity();
        let stop = move |_: &mut Window, cx: &mut gpui::App| {
            chat.update(cx, |chat, cx| {
                chat.answering = false;
                cx.notify();
            })
            .ok();
        };
        let send = cx.processor(|chat, message: TokenText, _, cx| {
            cx.notify();
            chat.send(&message)
        });
        Composer::new("message", "Message")
            .placeholder("Write a message")
            .files(Rules::new().multiple(), files, choose)
            .on_remove(cx.listener(|chat, key: &str, _, cx| {
                if let Ok(at) = key.parse::<usize>() {
                    chat.files.remove(at);
                    cx.notify();
                }
            }))
            .answering(self.answering, stop)
            .build(theme(false), &self.composer, send, window, cx)
    }
}
```

Nothing is sent while the message is empty, while the app answers, or while a file uploads or has failed. Show that with `FileItem::progress` and `FileItem::failed`, and add `on_retry` for a button that tries again. `FileItem::preview` shows a picture.

Enter sends and Shift+Enter adds a line. `enter_adds_line(true)` turns that around, and then ⌘ Enter or Ctrl Enter sends. Add your own controls to the row below the text with `start`.

When a server decides whether the message is taken, return `false` and clear `editor()` once it agrees.

For mentions, make a [trigger menu](crate::examples::trigger_menu) with `editor()`. A [`Field`](crate::Field) around the composer shows a label.
