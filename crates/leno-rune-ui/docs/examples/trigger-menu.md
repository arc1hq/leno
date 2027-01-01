Bind any text field to the menu, and mount the menu inside `overlay::root`. `Cx::caret` says where the text is being edited. Pass the same items to both and to `Model::on`.

```rust
use leno_rune::overlay;
use leno_rune_ui::{
    Textarea, TriggerMenu, theme,
    trigger_menu::{Boundary, Input, Item, Model, Rule, rows},
};
use rune::{Cx, El, Env, Key, Runtime, TextEdit, Tx, col};

struct Comment {
    edit: TextEdit,
    menu: Model,
}

fn items(menu: &Model) -> Vec<Item<'static>> {
    match menu.active().map(|found| found.rule) {
        Some(0) => vec![
            Item::new("ada", "Ada Lovelace").description("Engine").group(0),
            Item::new("grace", "Grace Hopper").description("Compilers").group(0),
            Item::new("docs", "Docs team").group(1),
        ],
        Some(_) => vec![Item::new("close", "Close issue").keywords("done")],
        None => Vec::new(),
    }
}

fn on_menu(comment: &mut Comment, input: Input<String>, tx: &mut Tx) {
    let items = items(&comment.menu);
    if let Some(choice) = comment.menu.on("suggestions", input, &rows(&items), tx) {
        let sign = if choice.found.rule == 0 { "@" } else { "/" };
        let text = format!("{sign}{}", choice.key);
        comment.menu.insert(&mut comment.edit, &choice.found, text.as_str());
    }
}

fn view(comment: &Comment, cx: &mut Cx<Comment>) -> El {
    let items = items(&comment.menu);
    let menu = TriggerMenu::new("suggestions", "Suggestions").groups(&["People", "Teams"]);
    let bind = menu.field(
        &comment.menu,
        &items,
        |s: &mut Comment| &mut s.edit,
        |s| &mut s.menu,
        on_menu,
    );
    let field = Textarea::new("comment", "Comment")
        .placeholder("Type @ for people or / for commands")
        .bind(&bind)
        .build(theme(false), &comment.edit, |s: &mut Comment| &mut s.edit, |_, _, _| {});
    let list = menu.build(
        theme(false),
        &comment.menu,
        &items,
        ("comment", cx.caret("comment")),
        |s: &mut Comment| &mut s.menu,
        on_menu,
    );
    overlay::root(col().w_full().h_full().child(field).child(list))
}

let menu = Model::new([Rule::new("@"), Rule::new("/").boundary(Boundary::Start)]);
let comment = Comment { edit: TextEdit::new(""), menu };
let mut app = Runtime::new(comment, view, (300.0, 300.0), Env::default());
app.frame(0.0);
app.click("comment");
app.frame(0.0);
for letter in ["@", "g", "r"] {
    app.key(Key::Text(letter.into()).into());
    app.frame(0.0);
}
app.key(Key::Enter.into());
app.frame(0.0);
assert_eq!(app.state.edit.text, "@grace ");
```

The model needs every input, including those that do not choose. `insert` replaces the trigger and what was typed after it, and undo takes it back in one step. To refuse a choice, or to run a command instead of writing it, leave out the call.

When a server does the search, create the model with `.matching(Matching::External)`, look up `found.query` and send `Input::RowsChanged` when the rows arrive. With `.empty("")` no list shows until there is a match.
