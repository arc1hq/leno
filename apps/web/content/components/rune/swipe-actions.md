## API reference

| Call | Effect |
| --- | --- |
| [`SwipeActions::new`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Item::start`](./api/leno_rune_ui/swipe_actions/struct.Item.html#method.start) | Sets the buttons before the row. `end` sets the ones after it. |
| [`Action::new`](./api/leno_rune_ui/swipe_actions/struct.Action.html#method.new) | Takes a key and a label. `icon` adds an icon above the label. |
| [`Action::tone`](./api/leno_rune_ui/swipe_actions/struct.Action.html#method.tone) | Colors a button: `Neutral`, `Accent`, `Success`, `Warning` or `Danger`. |
| [`content`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.content) | Draws a row. Without it, a row shows its label. |
| [`on_press`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.on_press) | Makes the rows pressable and receives the key of the row. |
| [`full_swipe`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.full_swipe) | Pass `false` to stop a long swipe from running the first action of its side. |
| [`more_label`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.more_label) | Names the button that shows the actions. The default is “Show actions”. |
| [`rtl`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.rtl) | Puts the start on the right. |
| [`build`](./api/leno_rune_ui/swipe_actions/struct.SwipeActions.html#method.build) | Takes the items, a `swipe_actions::Model`, where the app keeps it and a handler for the chosen action. |
| [`Model::show`](./api/leno_rune/swipe_actions/struct.Model.html#method.show) | Shows the buttons of a row. `close` hides them. |
| [`Model::poll`](./api/leno_rune/swipe_actions/struct.Model.html#method.poll) | Lets go of a row after a trackpad swipe. Call it from Rune’s poll hook. |

The handler receives the keys of the row and the action. Return `false` to refuse, which keeps the buttons in view.

A long swipe runs the action at the edge, which is the first of its side. Put one there that people can undo.

## Styling

`style_row` and `style_action` restyle the rows and the buttons. Keep the rows opaque, because the buttons lie behind them. Rows use the sizes in `metrics.table`.

## Accessibility

The list has one Tab stop. Up and Down go from row to row, Left and Right show its buttons and move through them, Enter runs one and Escape closes the row. Each row also has a button for the mouse that shows its actions. Hidden buttons stay out of the keyboard’s way.
