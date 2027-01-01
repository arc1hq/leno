The value is the text itself. Suggestions appear while typing, and Return keeps the text unless an arrow key has reached a suggestion.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Autocomplete, autocomplete::{Item, Model, Row}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

#[derive(Default)]
struct Profile {
    language: Model,
}

fn languages() -> [Row<'static, String>; 3] {
    ["English", "French", "Spanish"].map(|label| Row::Item(Item::new(label.to_owned(), label)))
}

fn view(profile: &Profile, _: &mut Cx<Profile>) -> El {
    let field = Autocomplete::new("language", "Language")
        .placeholder("Start typing")
        .build(theme(false), &profile.language, &languages(),
            |s: &mut Profile| &mut s.language,
            |s, input, tx| {
                s.language.on("language", input, &languages(), tx);
            });
    overlay::root(col().w_full().h_full().child(field.max_w(248.0)))
}

let mut app = Runtime::new(Profile::default(), view, (300.0, 300.0), Env::default());
app.frame(0.0);
app.click("language");
app.frame(0.0);
app.key(Key::Text("fr".into()).into());
app.key(Key::Down.into());
app.key(Key::Enter.into());
app.frame(0.0);
assert_eq!(app.state.language.value(), "French");
```

The list hides when nothing matches. Set `empty` to show a message instead.

To load suggestions from a server, see Combobox. Pass an `AsyncOptions` to the model's `poll`, and set `loading` and `failed` the same way.
