## API reference

| Call | Effect |
| --- | --- |
| [`Drawer::new`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.new) | Takes the theme, the trigger’s label, a title, a description and the close button’s label. |
| [`side`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.side) | Slides in from the bottom, top, left or right. |
| [`snaps`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.snaps) | Lets the drawer rest at several sizes. |
| [`content`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.content) | Adds an element below the description. It scrolls when it does not fit. |
| [`action`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.action) | Adds a button beside the close button. |
| [`build`](./api/leno_rune_ui/drawer/struct.Drawer.html#method.build) | Takes a model from `drawer::model` and where that is kept. |

### Sizes

[`Snaps::new`](./api/leno_rune/drawer/struct.Snaps.html#method.new) takes the sizes, and the drawer opens at the first. A [`SnapPoint`](./api/leno/behavior/snap_points/enum.SnapPoint.html) is a number of `Points`, a `Fraction` of the window or the size of the `Content`.

| Call | Effect |
| --- | --- |
| [`Snaps::start`](./api/leno_rune/drawer/struct.Snaps.html#method.start) | Opens at another size than the first. |
| [`Snaps::modal_above`](./api/leno_rune/drawer/struct.Snaps.html#method.modal_above) | Keeps the page behind usable up to this size. There is no scrim then, and a press on the page does not close the drawer. |
| [`Snaps::on_change`](./api/leno_rune/drawer/struct.Snaps.html#method.on_change) | Runs when the drawer moves to another size. |
| `Model::snap_to` | Moves the drawer to a size from your code. |

People drag the drawer to a size or flick it there. The handle also takes focus: the arrow keys go to the next size, Home and End to the smallest and the largest, and Enter goes around. Dragging below the smallest size closes the drawer.

## Styling

Corners away from the window’s edge use `radii.xl`. Sizes and timing are in `metrics.drawer`.

## Accessibility

Focus stays inside the drawer and returns to the trigger on close. The close button and Esc do the same as dragging it away. While `modal_above` keeps the page usable, Tab leaves the drawer. The handle is a slider that says the size.
