## API reference

| Call | Effect |
| --- | --- |
| [`Resizable::new`](./api/leno_gpui_ui/resizable/struct.Resizable.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Resizable::pane`](./api/leno_gpui_ui/resizable/struct.Resizable.html#method.pane) | Adds a pane with a name, its limits and its content. |
| [`Resizable::vertical`](./api/leno_gpui_ui/resizable/struct.Resizable.html#method.vertical) | Stacks the panes. |
| [`Resizable::grip`](./api/leno_gpui_ui/resizable/struct.Resizable.html#method.grip) | Draws a handle on each divider. |
| [`Resizable::on_resize`](./api/leno_gpui_ui/resizable/struct.Resizable.html#method.on_resize) | Runs once after each finished change. Save the shares it receives, and pass them to `Model::restored` later. |
| [`Resizable::build`](./api/leno_gpui_ui/resizable/struct.Resizable.html#method.build) | Takes a `resizable::Model` stored in the view. |

[GPUI bindings](./api/leno_gpui/resizable/index.html)

## Styling

The divider is a `border` line that lights up under the pointer. Sizes are in `metrics.divider`. The panes fill their parent, so give it a height.

## Accessibility

Each divider reports the size of the pane before it. Everything a drag can do also works from the keyboard.
