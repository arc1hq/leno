`Combobox` opens its list under the field, so mount it inside `overlay::root`. Pass the same rows to `build` and `Model::on`.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Combobox, combobox::{Item, Model, Row}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Issue {
    tags: Model,
}

fn tags() -> [Row<'static, String>; 3] {
    [("bug", "Bug"), ("design", "Design"), ("docs", "Docs")]
        .map(|(key, label)| Row::Item(Item::new(key.into(), label)))
}

fn view(issue: &Issue, _: &mut Cx<Issue>) -> El {
    let field = Combobox::new("tags", "Tags")
        .placeholder("Add tags")
        .clear("Clear tags")
        .build(theme(false), &issue.tags, &tags(), |s: &mut Issue| &mut s.tags,
            |s, input, tx| {
                s.tags.on("tags", input, &tags(), tx);
            });
    overlay::root(col().w_full().h_full().child(field.max_w(248.0)))
}

let issue = Issue { tags: Model::multiple(vec!["bug".into()]) };
let mut app = Runtime::new(issue, view, (300.0, 300.0), Env::default());
app.frame(0.0);
app.click("tags");
app.frame(0.0);
app.key(Key::Text("do".into()).into());
app.key(Key::Enter.into());
app.frame(0.0);
assert_eq!(app.state.tags.chosen(), ["bug", "docs"]);
```

For one choice use `Model::single(chosen, &rows)`. `on` returns true when the choice changes.

### Groups and other words

Rows of one group follow its label. `search` adds words that find a row without showing them.

```rust
use leno_rune_ui::combobox::{Item, Row};

let groups = ["Fruit", "Bread"];
let rows = [
    Row::Label(0),
    Row::Item(Item::new("apple".to_owned(), "Apple").group(0)),
    Row::Label(1),
    Row::Item(Item::new("rye".to_owned(), "Rye").search("sourdough").group(1)),
];
let field = leno_rune_ui::Combobox::new("food", "Food").groups(&groups);
# let _ = (rows, field);
```

### Rows from a server

`Matching::External` draws rows as they come. Fetch when the text changes and send `Input::RowsChanged` once the new rows are in app state.

```rust
use leno_rune_ui::combobox::{Input, Item, Matching, Model, Row};
use rune::Tx;

struct Search { people: Model, found: Vec<(String, String)> }

fn rows(found: &[(String, String)]) -> Vec<Row<'_, String>> {
    found.iter().map(|(key, name)| Row::Item(Item::new(key.clone(), name))).collect()
}

fn arrived(search: &mut Search, found: Vec<(String, String)>, tx: &mut Tx) {
    search.found = found;
    search.people.on("people", Input::RowsChanged, &rows(&search.found), tx);
}

let people = Model::single(None, &[]).matching(Matching::External);
# let mut search = Search { people, found: Vec::new() };
# arrived(&mut search, vec![("ada".into(), "Ada".into())], &mut Tx::default());
```
