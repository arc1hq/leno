Keep a model in app state and pass each pressed key to it. `Model::single` closes one item when another opens.

```rust
use leno_rune_ui::{Accordion, accordion::{Input, Model}, label, theme};
use rune::{Cx, El, Env, Runtime, col};

fn view(open: &Model, _: &mut Cx<Model>) -> El {
    let style = theme(false);
    let answer = |text| {
        label(text, style.metrics.disclosure.content, style.muted).wrap().w_full()
    };
    col().w_full().child(
        Accordion::new(style)
            .item("trial", "Can I try it first?", answer("Yes, for 14 days."))
            .item("export", "Can I export my data?", answer("Yes, as a zip file."))
            .build("questions", open, |open: &mut Model, key, _| {
                open.on(&key.to_owned(), Input::Toggle);
            }),
    )
}

let mut app = Runtime::new(Model::single(), view, (300.0, 200.0), Env::default());
app.frame(0.0);
for question in ["trial", "export"] {
    app.click(question);
    app.frame(0.0);
}
assert!(app.state.is_open("export") && !app.state.is_open("trial"));
```
