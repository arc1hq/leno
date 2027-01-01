## API reference

| Call | Effect |
| --- | --- |
| [`Tree::new`](./api/leno_gpui_ui/tree/struct.Tree.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Tree::icon`](./api/leno_gpui_ui/tree/struct.Tree.html#method.icon) | Chooses an icon for each row. `tree::files` draws folders and files. |
| [`Tree::style_row`](./api/leno_gpui_ui/tree/struct.Tree.html#method.style_row) | Restyles every row. |
| [`Tree::build`](./api/leno_gpui_ui/tree/struct.Tree.html#method.build) | Takes the items, a `tree::Model` and a handler that receives the key of a newly selected row. |
| [`Tree::reorder`](./api/leno_gpui_ui/tree/struct.Tree.html#method.reorder) | Lets people move the rows. The handler receives the key that moved, its new parent and place, and all items in their new order. |
| [`Tree::deepest`](./api/leno_gpui_ui/tree/struct.Tree.html#method.deepest) | Limits how deep a row may move, counted from 1. |
| [`Handler::accept`](./api/leno_gpui/reorder/struct.Handler.html#method.accept) | Refuses a move when it returns `false`. |

Save the items that `reorder` reports, or the row goes back. Rows move between others and into branches, and a closed branch opens when a drag rests on it.

[GPUI bindings](./api/leno_gpui/tree/index.html)

## Styling

Each level moves in by `metrics.tree.indent`.

## Accessibility

Rows report their level, position and whether they are open or selected. The tree has one Tab stop.

When rows can move, Space picks one up. Up and Down move it, Left and Right change its level, Space or Enter drops it and Escape puts it back. Each new place is announced.
