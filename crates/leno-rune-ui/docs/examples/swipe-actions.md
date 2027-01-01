The handler gets the keys of the row and the action. Return false to refuse, which keeps the buttons in view. Call `Model::poll` from the app's `poll` hook, because some trackpads never say that the fingers lifted.

```rust
use leno_rune_ui::{SwipeActions, swipe_actions::{Action, Item, Model, Tone}, theme};
use rune::{Cx, El, Env, Key, Runtime, Tx};

struct Inbox {
    swipes: Model,
    messages: Vec<String>,
}

fn act(inbox: &mut Inbox, row: &str, action: &str, _: &mut Tx) -> bool {
    if action != "read" {
        inbox.messages.retain(|title| title != row);
    }
    true
}

fn view(inbox: &Inbox, _: &mut Cx<Inbox>) -> El {
    let items: Vec<_> = inbox.messages.iter().map(|title| {
        Item::new(title, title)
            .start([Action::new("read", "Read").tone(Tone::Accent)])
            .end([
                Action::new("archive", "Archive").tone(Tone::Success),
                Action::new("delete", "Delete").tone(Tone::Danger),
            ])
    }).collect();
    SwipeActions::new(theme(false), "inbox", "Inbox")
        .build(&items, &inbox.swipes, |s: &mut Inbox| &mut s.swipes, act)
}

let inbox = Inbox {
    swipes: Model::new(),
    messages: vec!["Invoice".into(), "Lunch on Friday".into()],
};
let mut app = Runtime::new(inbox, view, (360.0, 200.0), Env::default());
app.poll = Some(|s, _, tx| s.swipes.poll(tx));
app.frame(0.0);
for key in [Key::Tab, Key::Left, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
    app.frame(0.0);
}
assert_eq!(app.state.messages, ["Lunch on Friday"]);
```

The first action of each side sits at the edge, and a full swipe runs it. Put an action there that people can undo, or turn this off with `full_swipe(false)`.

`content` draws the row itself, and `on_press` makes it pressable. Each row also has a button that shows its actions, for a mouse. Name it in the language of your app with `more_label`.
