Share one model between the triggers of a view, and poll it so that cards open. A card opens after the pointer rests on its trigger, or on keyboard focus, and stays open while the pointer or focus is inside.

```rust
use leno_rune::overlay;
use leno_rune_ui::{ButtonKind, Controls, HoverCard, hover_card::Model, label, theme};
use rune::{Cx, El, Env, Runtime, row};

struct Commit {
    card: Model,
}

fn view(commit: &Commit, _: &mut Cx<Commit>) -> El {
    let style = theme(false);
    let author = Controls::new(style)
        .button("author", "Grace Hopper", ButtonKind::Link, |_: &mut Commit, _| {});
    let about = label("Compiler engineer in New York", theme::TYPE.body, style.ink);
    let author = HoverCard::new(style, "author", "Grace Hopper")
        .build(author, about, &commit.card, |s: &mut Commit| &mut s.card);
    overlay::root(row().w_full().h_full().center().child(author))
}

let commit = Commit { card: Model::new("card") };
let mut app = Runtime::new(commit, view, (400.0, 240.0), Env::default());
app.poll = Some(|commit, _, tx| commit.card.poll(tx));
app.frame(0.0);

let (x, y) = app.find("author").unwrap();
app.pointer_move(x, y);
app.frame(0.0);
app.frame(1.0);
assert!(app.state.card.is_open());
```

Touch does not open a card, so keep what it holds available elsewhere too.
