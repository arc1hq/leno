The model holds the current card, the selection and the move in progress. Your app keeps the cards. Save the new order when `on_move` reports it, or the cards go back after a second.

```rust
use gpui::{App, Context, SharedString, Window, div, prelude::*, px};
use leno_gpui_ui::{Board, board::{Card, Model}, theme};

struct Release {
    board: Model,
    columns: Vec<(SharedString, Vec<SharedString>)>,
}

impl Release {
    fn new(cx: &mut App) -> Self {
        Self {
            board: Model::new(cx),
            columns: vec![
                ("To do".into(), vec!["Write the notes".into(), "Draw the icon".into()]),
                ("Done".into(), Vec::new()),
            ],
        }
    }
}

impl Render for Release {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut board = Board::new(theme(false), "release", "Release 2.0");
        for (title, tasks) in &self.columns {
            let cards = tasks.iter().map(|task| Card::new(task.clone(), task.clone()));
            board = board.column(title.clone(), title.clone(), cards);
        }
        let release = cx.entity();
        let board = board
            .on_open(|task, _, _| println!("Open {task}"))
            .on_move(move |change, _, cx| {
                release.update(cx, |release, cx| {
                    release.columns.clone_from(&change.value);
                    cx.notify();
                });
            })
            .build(&self.board, |task, _, _| task.to_owned(), window, cx);

        div().w(px(800.)).h(px(400.)).child(board)
    }
}
```

`accepts` decides which cards a column takes. To say no only after a drop, call `Model::refuse` in `on_move`. With Shift, ⌘ or Ctrl, a click selects several cards that then move together. A button inside a card keeps its own presses when it can take focus. Anything else that listens for clicks there should call `cx.stop_propagation()`, or the card opens as well.
