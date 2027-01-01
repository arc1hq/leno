The handler gets the keys of the row and the action. Return false to refuse, which keeps the buttons in view.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{SwipeActions, swipe_actions::{Action, Item, Model, Tone}, theme};

struct Inbox {
    swipes: Model,
    messages: Vec<&'static str>,
}

impl Inbox {
    fn new(cx: &App) -> Self {
        Self { swipes: Model::new(cx), messages: vec!["Invoice", "Lunch on Friday"] }
    }
}

impl Render for Inbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<_> = self.messages.iter().map(|title| {
            Item::new(*title, *title)
                .start([Action::new("read", "Read").tone(Tone::Accent)])
                .end([
                    Action::new("archive", "Archive").tone(Tone::Success),
                    Action::new("delete", "Delete").tone(Tone::Danger),
                ])
        }).collect();
        let view = cx.entity();
        SwipeActions::new(theme(false), "inbox", "Inbox").build(
            &items,
            &self.swipes,
            move |row, action, _, cx| {
                view.update(cx, |view, cx| {
                    if action != "read" {
                        view.messages.retain(|title| *title != row);
                    }
                    cx.notify();
                });
                true
            },
            window,
            cx,
        )
    }
}
```

The first action of each side sits at the edge, and a full swipe runs it. Put an action there that people can undo, or turn this off with `full_swipe(false)`.

`content` draws the row itself, and `on_press` makes it pressable. Each row also has a button that shows its actions, for a mouse. Name it in the language of your app with `more_label`.
