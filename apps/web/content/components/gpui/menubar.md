## API reference

| Call | Effect |
| --- | --- |
| [`Menubar::new`](./api/leno_gpui_ui/menubar/struct.Menubar.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Menubar::menu`](./api/leno_gpui_ui/menubar/struct.Menubar.html#method.menu) | Adds a menu with a label and its rows. |
| [`Menubar::menu_enabled`](./api/leno_gpui_ui/menubar/struct.Menubar.html#method.menu_enabled) | Pass `false` to block a menu. |
| [`Menubar::leading`](./api/leno_gpui_ui/menubar/struct.Menubar.html#method.leading) | Draws an icon before each row’s label. |
| [`Menubar::build`](./api/leno_gpui_ui/menubar/struct.Menubar.html#method.build) | Takes a `menubar::Model` and a handler that receives a `Selection` with the menu’s index and the path of the chosen row. |

[GPUI bindings](./api/leno_gpui/menubar/index.html)

## Styling

The open menu’s label is raised like a selected tab. Sizes are in `metrics.menubar`.

## Accessibility

The bar has one Tab stop. While a menu is open, the left and right arrows and the pointer move to its neighbors.
