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

### Options from a server

An `AsyncOptions` loads what someone types, and the next page as the end of the list comes near. Pass it to `Model::poll` from the app's `poll` hook, and send `Input::RowsChanged` when that returns true.

```rust
use leno_rune::async_options::{AsyncOptions, Options, Page};
use leno_rune_ui::{Combobox, combobox::{Input, Item, Model, Row}, theme};
use rune::{Cx, El, Tx};

struct Issue {
    people: AsyncOptions<String, String>,
    owner: Model,
}

fn issue() -> Issue {
    // This runs off the main thread, so it can wait for a server.
    let people = AsyncOptions::new(Options::default(), |query, page| {
        Ok(Page { items: vec![format!("{query} {page}")], has_more: page < 3 })
    });
    Issue { people, owner: Model::single(None, &[]) }
}

fn rows(names: &[String]) -> Vec<Row<'_, String>> {
    names.iter().map(|name| Row::Item(Item::new(name.clone(), name))).collect()
}

fn on_owner(issue: &mut Issue, input: Input<String>, tx: &mut Tx) {
    issue.owner.on("owner", input, &rows(&issue.people.state().items), tx);
}

fn view(issue: &Issue, _: &mut Cx<Issue>) -> El {
    Combobox::new("owner", "Owner")
        .loading("Loading people")
        .failed("Could not load people", "Try again")
        .results(&|count| format!("{count} people found"))
        .build(theme(false), &issue.owner, &rows(&issue.people.state().items),
            |s: &mut Issue| &mut s.owner, on_owner)
}

// Pass this to `AppSpec::poll`, and the waker of `AppSpec::setup` to `AsyncOptions::set_waker`.
fn poll(issue: &mut Issue, _: f64, tx: &mut Tx) -> bool {
    let changed = issue.owner.poll(&mut issue.people, tx);
    if changed {
        on_owner(issue, Input::RowsChanged, tx);
    }
    changed
}
# let _ = (issue, view, poll);
```

`loading` appears only when an answer takes a while. In a browser nothing may wait, so start the request in `AsyncOptions::with_reply` and send the answer when it comes.

### Rows that you load yourself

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
