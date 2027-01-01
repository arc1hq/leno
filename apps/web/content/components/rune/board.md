## API reference

| Call | Effect |
| --- | --- |
| [`Board::new`](./api/leno_rune_ui/board/struct.Board.html#method.new) | Takes the theme, a key and an accessible name. |
| [`column`](./api/leno_rune_ui/board/struct.Board.html#method.column) | Adds a column with a key, a title and its cards. Card keys are unique across the board. |
| [`Card::new`](./api/leno_rune/transfer/struct.Card.html#method.new) | Takes a key and the name that a screen reader says. `disabled` keeps a card in its place. |
| [`accepts`](./api/leno_rune_ui/board/struct.Board.html#method.accepts) | Decides which cards a column takes, from the keys of the card and the column. |
| [`on_move`](./api/leno_rune_ui/board/struct.Board.html#method.on_move) | Receives the new order of every column. Save it, or the cards go back after a second. |
| [`on_open`](./api/leno_rune_ui/board/struct.Board.html#method.on_open) | Receives the key of a card after a click or Enter. |
| [`empty`](./api/leno_rune_ui/board/struct.Board.html#method.empty) | Sets the text of a column without cards. |
| [`build`](./api/leno_rune_ui/board/struct.Board.html#method.build) | Takes a `board::Model` and a function that draws the content of a card from its key. |
| [`Model::refuse`](./api/leno_rune/transfer/struct.Model.html#method.refuse) | Puts unsaved cards back at once. Call it in `on_move` to say no after a drop. |
| [`Model::select`](./api/leno_rune/transfer/struct.Model.html#method.select) | Selects cards, which then move together. `selected` returns them. |
| [`Model::poll`](./api/leno_rune/transfer/struct.Model.html#method.poll) | Puts back a move that the app did not save. Call it from Rune’s poll hook. |

Mount the board under [`overlay::root`](./api/leno_rune/overlay/fn.root.html), so that a dragged card is above everything else.

## Styling

Columns scroll when the parent has a height, and the board scrolls sideways when they do not fit. `style_column` and `style_card` restyle the parts. Set the column width and other sizes in `metrics.board`.

## Accessibility

The board has one Tab stop, and the arrow keys go from card to card. Space picks up the current card, the arrows move it, Space drops it and Escape puts it back. Left and Right skip columns that do not take it. Shift and Space selects a card, as does a click with Shift, ⌘ or Ctrl. Each move is announced with the names of the card and the column.
