## API reference

| Call | Effect |
| --- | --- |
| [`Resizable::new`](./api/leno_rune_ui/resizable/struct.Resizable.html#method.new) | Takes the theme, a key and an accessible name. |
| [`pane`](./api/leno_rune_ui/resizable/struct.Resizable.html#method.pane) | Adds a pane with a name, its limits and its content. |
| [`vertical`](./api/leno_rune_ui/resizable/struct.Resizable.html#method.vertical) | Stacks the panes. |
| [`grip`](./api/leno_rune_ui/resizable/struct.Resizable.html#method.grip) | Draws a handle on each divider. |
| [`build`](./api/leno_rune_ui/resizable/struct.Resizable.html#method.build) | Takes a `resizable::Model` and a handler for its events. Pass each event to `Model::on`, which returns `true` when a layout is worth saving. |

Save `Model::shares` to keep a layout, and pass them to `Model::restored` later.

## Styling

The divider is a `border` line that lights up under the pointer. Sizes are in `metrics.divider`. The panes fill their parent, so give it a height.

## Accessibility

Each divider reports the size of the pane before it. Everything a drag can do also works from the keyboard.
