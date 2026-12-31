## API reference

| Call | Effect |
| --- | --- |
| [`Toolbar::new`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Toolbar::button`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.button) | Adds a button with a key, a label and a handler. |
| [`Toolbar::toggle`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.toggle) | Adds a button that stays pressed. The handler receives the new state. |
| [`Toolbar::item`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.item) | Adds an `Item`, which can show an icon or be disabled on its own. |
| [`Toolbar::group`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.group) | Names items that belong together. |
| [`Toolbar::separator`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.separator) | Adds a line between items. |
| [`Toolbar::vertical`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.vertical) | Stacks the items. |
| [`Toolbar::build`](./api/leno_gpui_ui/toolbar/struct.Toolbar.html#method.build) | Returns the bar. |

[GPUI bindings](./api/leno_gpui/toolbar/index.html)

## Styling

The bar is a `tab_track` well. Sizes are in `metrics.toolbar`.

## Accessibility

The bar has one Tab stop, and arrow keys skip disabled controls. Icons are decorative, and each control keeps its label.
