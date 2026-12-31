## API reference

| Call | Effect |
| --- | --- |
| [`Tree::new`](./api/leno_gpui_ui/tree/struct.Tree.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Tree::icon`](./api/leno_gpui_ui/tree/struct.Tree.html#method.icon) | Chooses an icon for each row. `tree::files` draws folders and files. |
| [`Tree::style_row`](./api/leno_gpui_ui/tree/struct.Tree.html#method.style_row) | Restyles every row. |
| [`Tree::build`](./api/leno_gpui_ui/tree/struct.Tree.html#method.build) | Takes the items, a `tree::Model` and a handler that receives the key of a newly selected row. |

[GPUI bindings](./api/leno_gpui/tree/index.html)

## Styling

Each level moves in by `metrics.tree.indent`.

## Accessibility

Rows report their level, position and whether they are open or selected. The tree has one Tab stop.
