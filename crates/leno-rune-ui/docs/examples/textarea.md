Return inserts a line. Command-Return, or Ctrl-Return off macOS, sends `InputEvent::Submit`.

```rust
use leno_rune_ui::{InputEvent, Textarea, theme};
use rune::{El, TextEdit};

#[derive(Default)]
struct Review {
    comment: TextEdit,
    sent: Vec<String>,
}

fn comment(review: &Review) -> El {
    Textarea::new("comment", "Comment")
        .placeholder("What should change?")
        .description("Visible to everyone on the project")
        .rows(4)
        .build(theme(false), &review.comment, |s: &mut Review| &mut s.comment,
            |s, event, _| {
                if matches!(event, InputEvent::Submit) {
                    s.sent.push(s.comment.text.clone());
                    s.comment.clear();
                }
            })
        .max_w(320.0)
}

let _ = comment(&Review::default());
```
