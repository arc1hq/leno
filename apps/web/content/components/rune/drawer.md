## API reference

| Call | Effect |
| --- | --- |
| [`Drawer::new`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.new) | Takes the theme, the trigger’s label, a title, a description and the close button’s label. |
| [`side`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.side) | Slides in from the bottom, top, left or right. |
| [`content`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.content) | Adds an element below the description. It scrolls when it does not fit. |
| [`action`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.action) | Adds a button beside the close button. |
| [`build`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.build) | Takes a model from `drawer::model` and where that is kept. |

## Styling

Corners away from the window’s edge use `radii.xl`. Sizes and timing are in `metrics.drawer`.

## Accessibility

Focus stays inside the drawer and returns to the trigger on close. The close button and Esc do the same as dragging it away.
