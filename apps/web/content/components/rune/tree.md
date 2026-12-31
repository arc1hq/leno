## API reference

| Call | Effect |
| --- | --- |
| [`Tree::new`](./api/leno_rune_ui/tree/struct.Tree.html#method.new) | Takes the theme, a key and an accessible name. |
| [`icon`](./api/leno_rune_ui/tree/struct.Tree.html#method.icon) | Chooses an icon for each row. `tree::files` draws folders and files. |
| [`style_row`](./api/leno_rune_ui/tree/struct.Tree.html#method.style_row) | Restyles every row. |
| [`build`](./api/leno_rune_ui/tree/struct.Tree.html#method.build) | Takes the items, a `tree::Model` and a handler for its events. Pass each event to `Model::on`, which returns `true` when the selection changes. |

Build items from paths with [`tree_from_paths`](./api/leno/behavior/tree_collection/fn.tree_from_paths.html). The model keeps the open branches and the selected row.

## Styling

Each level moves in by `metrics.tree.indent`.

## Accessibility

Rows report their level, position and whether they are open or selected. The tree has one Tab stop.
