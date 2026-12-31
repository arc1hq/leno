## API reference

| Call | Effect |
| --- | --- |
| [`Toolbar::new`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.new) | Takes the theme, a key and an accessible name. |
| [`button`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.button) | Adds a button from [`Controls`](./components/rune/button). |
| [`toggle`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.toggle) | Adds a button that stays pressed, from [`Controls::toggle`](./components/rune/toggle). |
| [`group`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.group) | Names controls that belong together. |
| [`separator`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.separator) | Adds a line between controls. |
| [`vertical`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.vertical) | Stacks the controls. |
| [`build`](./api/leno_rune_ui/toolbar/struct.Toolbar.html#method.build) | Returns the bar. |

## Styling

The bar is a `tab_track` well. Sizes are in `metrics.toolbar`.

## Accessibility

The bar has one Tab stop, and arrow keys skip disabled controls. A control that shows only an icon still needs a name.
