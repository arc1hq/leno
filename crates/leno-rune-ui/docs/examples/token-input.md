```rust
use leno_rune::overlay;
use leno_rune_ui::{
    InputEvent, TokenInput, TriggerMenu, theme,
    token_input::{self, Token, TokenText},
    trigger_menu::{Input, Item, Model, Rule, rows},
};
use rune::{Cx, El, Env, Key, Runtime, TextEdit, Tx, col};

const PEOPLE: [(&str, &str); 2] = [("1", "Ada Lovelace"), ("2", "Grace Hopper")];

struct Composer {
    edit: TextEdit,
    people: Model,
    sent: Vec<TokenText>,
}

fn people() -> [Item<'static>; 2] {
    PEOPLE.map(|(id, name)| Item::new(id, name))
}

fn on_people(composer: &mut Composer, input: Input<String>, tx: &mut Tx) {
    let Some(choice) = composer.people.on("people", input, &rows(&people()), tx) else {
        return;
    };
    if let Some((id, name)) = PEOPLE.iter().find(|(id, _)| *id == choice.key) {
        let token = Token::new("person", *id, *name);
        composer.people.insert(&mut composer.edit, &choice.found, token);
    }
}

fn view(composer: &Composer, cx: &mut Cx<Composer>) -> El {
    let menu = TriggerMenu::new("people", "People");
    let bind = menu.field(
        &composer.people,
        &people(),
        |s: &mut Composer| &mut s.edit,
        |s| &mut s.people,
        on_people,
    );
    let field = TokenInput::new("message", "Message")
        .placeholder("Type @ to mention someone")
        .rows(3)
        .return_submits(true)
        .bind(&bind)
        .build(theme(false), &composer.edit, |s: &mut Composer| &mut s.edit,
            |s, event, _| {
                if event == InputEvent::Submit {
                    s.sent.push(token_input::value(&s.edit));
                    s.edit = token_input::editor("");
                }
            });
    let list = menu.build(
        theme(false),
        &composer.people,
        &people(),
        ("message", cx.caret("message")),
        |s: &mut Composer| &mut s.people,
        on_people,
    );
    overlay::root(col().w_full().h_full().child(field).child(list))
}

let composer = Composer {
    edit: token_input::editor(""),
    people: Model::new([Rule::new("@")]),
    sent: Vec::new(),
};
let mut app = Runtime::new(composer, view, (300.0, 300.0), Env::default());
app.frame(0.0);
app.click("message");
app.frame(0.0);
app.key(Key::Text("@".into()).into());
app.frame(0.0);
app.key(Key::Enter.into());
app.frame(0.0);
app.key_up(Key::Enter.into());
app.key(Key::Enter.into());
app.frame(0.0);
assert_eq!(app.state.sent[0].encode(), "[@Ada Lovelace](person:1) ");
```

`token_input::value` returns the text and its tokens. `encode` writes them as plain text to store, such as `Ask [@Ada Lovelace](person:1)`, and `TokenText::decode` reads that back for `token_input::editor`. Without `rows` the field has one line. Use `icon` to draw a glyph for each kind of token.

`return_submits` lets Return send the message. Shift-Return still adds a line.
