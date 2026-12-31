Store the proposed state to open or close the panel.

```rust
use leno_rune_ui::{Collapsible, label, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

fn view(open: &bool, _: &mut Cx<bool>) -> El {
    let style = theme(false);
    let codes = label("Each code works once.", style.metrics.disclosure.content, style.muted);
    col().w_full().child(
        Collapsible::new(style, "Recovery codes", *open)
            .build("codes", codes, |open: &mut bool, next, _| *open = next),
    )
}

let mut app = Runtime::new(false, view, (300.0, 120.0), Env::default());
app.frame(0.0);
app.key(Key::Tab.into());
app.key(Key::Enter.into());
app.frame(0.0);
assert!(app.state);
```
