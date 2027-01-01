## API reference

| Call | Effect |
| --- | --- |
| [`Board::new`](./api/leno_gpui_ui/board/struct.Board.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Board::column`](./api/leno_gpui_ui/board/struct.Board.html#method.column) | Adds a column with a key, a title and its cards. Card keys are unique across the board. |
| [`Card::new`](./api/leno_gpui/transfer/struct.Card.html#method.new) | Takes a key and the name that a screen reader says. `disabled` keeps a card in its place. |
| [`Board::accepts`](./api/leno_gpui_ui/board/struct.Board.html#method.accepts) | Decides which cards a column takes, from the keys of the card and the column. |
| [`Board::on_move`](./api/leno_gpui_ui/board/struct.Board.html#method.on_move) | Receives the new order of every column. Save it, or the cards go back after a second. |
| [`Board::on_open`](./api/leno_gpui_ui/board/struct.Board.html#method.on_open) | Receives the key of a card after a click or Enter. |
| [`Board::empty`](./api/leno_gpui_ui/board/struct.Board.html#method.empty) | Sets the text of a column without cards. |
| [`Board::rtl`](./api/leno_gpui_ui/board/struct.Board.html#method.rtl) | Orders the columns from right to left. |
| [`Board::build`](./api/leno_gpui_ui/board/struct.Board.html#method.build) | Takes a `board::Model` and a function that draws the content of a card from its key. |
| [`Model::refuse`](./api/leno_gpui/transfer/struct.Board.html#method.refuse) | Puts unsaved cards back at once. Call it in `on_move` to say no after a drop. |
| [`Model::select`](./api/leno_gpui/transfer/struct.Board.html#method.select) | Selects cards, which then move together. `selected` returns them. |

A button in a card keeps its own presses when it can take focus. Anything else there that listens for clicks should call `cx.stop_propagation()`.

[GPUI bindings](./api/leno_gpui/transfer/index.html)

## Styling

Columns scroll when the parent has a height, and the board scrolls sideways when they do not fit. `style_column` and `style_card` restyle the parts. Set the column width and other sizes in `metrics.board`.

## Accessibility

The board has one Tab stop, and the arrow keys go from card to card. Space picks up the current card, the arrows move it, Space drops it and Escape puts it back. Left and Right skip columns that do not take it. Shift and Space selects a card, as does a click with Shift, ⌘ or Ctrl. Each move is announced with the names of the card and the column.
