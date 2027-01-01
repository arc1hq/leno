The app keeps the messages and the files. `on_send` returns whether it takes the message, and the text clears only then.

```rust
use leno_rune_ui::{Composer, FileItem, composer::Model, file_input::Rules, theme};
use rune::{Cx, El, Env, FileHandle, Key, Runtime};

struct Chat {
    composer: Model,
    files: Vec<FileHandle>,
    sent: Vec<String>,
    answering: bool,
}

fn view(chat: &Chat, _: &mut Cx<Chat>) -> El {
    let files = chat.files.iter().enumerate().map(|(at, file)| {
        FileItem::new(at.to_string(), file.name()).size(file.size().unwrap_or_default())
    });
    Composer::new("Message")
        .placeholder("Write a message")
        .files(Rules::new().multiple(), files, |s: &mut Chat, chosen, _| {
            s.files.extend(chosen.files);
        })
        .on_remove(|s, key, _| {
            if let Ok(at) = key.parse::<usize>() {
                s.files.remove(at);
            }
        })
        .answering(chat.answering, |s, _| s.answering = false)
        .build(theme(false), &chat.composer, |s| &mut s.composer, |s, message, _| {
            s.sent.push(message.encode());
            s.files.clear();
            s.answering = true;
            true
        })
}

let chat = Chat { composer: Model::new("message"), files: vec![], sent: vec![], answering: false };
let mut app = Runtime::new(chat, view, (360.0, 300.0), Env::default());
app.frame(0.0);
app.click("message");
app.frame(0.0);
app.key(Key::Text("Hello".into()).into());
app.frame(0.0);
app.key(Key::Enter.into());
app.frame(0.0);
assert_eq!(app.state.sent, ["Hello"]);
assert_eq!(app.state.composer.edit().text, "");
app.click("message-send");
app.frame(0.0);
assert!(!app.state.answering);
```

Nothing is sent while the message is empty, while the app answers, or while a file uploads or has failed. Show that with `FileItem::progress` and `FileItem::failed`, and add `on_retry` for a button that tries again. `FileItem::preview` shows a picture.

Enter sends and Shift+Enter adds a line. `enter_adds_line(true)` turns that around, and then ⌘ Enter or Ctrl Enter sends. Add your own controls to the row below the text with `start`.

When a server decides whether the message is taken, return `false` and clear `edit_mut` once it agrees.

For mentions, make a [trigger menu](crate::examples::trigger_menu) over `edit_mut`, and pass what its `field` returns to `bind`. A [`Field`](crate::Field) around the composer shows a label.
