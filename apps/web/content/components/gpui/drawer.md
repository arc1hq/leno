## API reference

| Call | Effect |
| --- | --- |
| [`Drawer::new`](./api/leno_gpui_ui/drawer/struct.Drawer.html#method.new) | Takes the theme, the trigger’s label, a title, a description and the close button’s label. |
| [`Drawer::side`](./api/leno_gpui_ui/drawer/struct.Drawer.html#method.side) | Slides in from the bottom, top, left or right. |
| [`Drawer::content`](./api/leno_gpui_ui/drawer/struct.Drawer.html#method.content) | Adds an element below the description. It scrolls when it does not fit. |
| [`Drawer::confirm`](./api/leno_gpui_ui/drawer/struct.Drawer.html#method.confirm) | Adds a second action that runs after the drawer closes. |
| [`Drawer::build`](./api/leno_gpui_ui/drawer/struct.Drawer.html#method.build) | Takes a `Popup::dialog` stored in the view. |

[GPUI bindings](./api/leno_gpui/panels/index.html)

## Styling

Corners away from the window’s edge use `radii.xl`. Sizes and timing are in `metrics.drawer`.

## Accessibility

Focus stays inside the drawer and returns to the trigger on close. The close button and Esc do the same as dragging it away.
