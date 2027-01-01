## API reference

| Call | Effect |
| --- | --- |
| [`Tree::new`](./api/leno_rune_ui/tree/struct.Tree.html#method.new) | Takes the theme, a key and an accessible name. |
| [`icon`](./api/leno_rune_ui/tree/struct.Tree.html#method.icon) | Chooses an icon for each row. `tree::files` draws folders and files. |
| [`style_row`](./api/leno_rune_ui/tree/struct.Tree.html#method.style_row) | Restyles every row. |
| [`build`](./api/leno_rune_ui/tree/struct.Tree.html#method.build) | Takes the items, a `tree::Model` and a handler for its events. Pass each event to `Model::on`, which returns `true` when the selection changes. |
| [`build_reorder`](./api/leno_rune_ui/tree/struct.Tree.html#method.build_reorder) | Like `build`, and lets people move the rows. Takes one more handler. Pass its events to `Model::on_move`. |
| [`deepest`](./api/leno_rune_ui/tree/struct.Tree.html#method.deepest) | Limits how deep a row may move, counted from 1. |
| [`Model::on_move`](./api/leno_rune/tree/struct.Model.html#method.on_move) | Returns the key that moved, its new parent and place, and all items in their new order. `on_move_with` can refuse the move. |

Build items from paths with [`tree_from_paths`](./api/leno/behavior/tree_collection/fn.tree_from_paths.html). The model keeps the open branches and the selected row.

Save the items that `on_move` returns, or the row goes back. Rows move between others and into branches, and a closed branch opens when a drag rests on it. Mount the tree under [`overlay::root`](./api/leno_rune/overlay/fn.root.html), which shows the name of the dragged row.

## Styling

Each level moves in by `metrics.tree.indent`.

## Accessibility

Rows report their level, position and whether they are open or selected. The tree has one Tab stop.

When rows can move, Space picks one up. Up and Down move it, Left and Right change its level, Space or Enter drops it and Escape puts it back. Each new place is announced.
