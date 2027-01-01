The model holds the current card, the selection and the move in progress. Your app keeps the cards. Save the new order when `on_move` reports it, and call `poll` so that an unsaved move goes back after a second.

```rust
use leno_rune_ui::{Board, board::{Card, Model}, theme};
use rune::{Cx, El, Env, Key, Runtime, col, text};

struct Release {
    board: Model,
    columns: Vec<(String, Vec<String>)>,
}

fn view(release: &Release, _: &mut Cx<Release>) -> El {
    let mut board = Board::new(theme(false), "release", "Release 2.0");
    for (title, tasks) in &release.columns {
        let cards = tasks.iter().map(|task| Card::new(task, task));
        board = board.column(title, title, cards);
    }
    let board = board
        .on_open(|_: &mut Release, task, _| println!("Open {task}"))
        .on_move(|release, change, _| release.columns = change.value.clone())
        .build(&release.board, |task| text(task).wrap());
    col().size(800.0, 400.0).child(board)
}

let list = |title: &str, tasks: &[&str]| {
    (title.to_owned(), tasks.iter().map(|task| (*task).to_owned()).collect())
};
let release = Release {
    board: Model::new(),
    columns: vec![list("To do", &["Write the notes", "Draw the icon"]), list("Done", &[])],
};
let mut app = Runtime::new(release, view, (800.0, 400.0), Env::default());
app.poll = Some(|release, _, tx| release.board.poll(tx));
app.frame(0.0);
app.update(|_, tx| tx.focus("release", true));
app.frame(0.0);
for key in [Key::Text(" ".into()), Key::Right, Key::Text(" ".into())] {
    app.key(key.into());
    app.frame(0.0);
}
assert_eq!(app.state.columns[1].1, ["Write the notes"]);
```

`accepts` decides which cards a column takes. To say no only after a drop, call `Model::refuse` in `on_move`. With Shift, ⌘ or Ctrl, a click selects several cards that then move together. Inside `overlay::root` the card under the pointer is above everything else in the window.
