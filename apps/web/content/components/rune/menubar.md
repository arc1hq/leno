## API reference

| Call | Effect |
| --- | --- |
| [`Menubar::new`](./api/leno_rune_ui/menubar/struct.Menubar.html#method.new) | Takes the theme, a key and an accessible name. |
| [`menu`](./api/leno_rune_ui/menubar/struct.Menubar.html#method.menu) | Adds a menu with a label and its rows. |
| [`menu_enabled`](./api/leno_rune_ui/menubar/struct.Menubar.html#method.menu_enabled) | Pass `false` to block a menu. |
| [`leading`](./api/leno_rune_ui/menubar/struct.Menubar.html#method.leading) | Draws an icon before each row’s label. |
| [`build`](./api/leno_rune_ui/menubar/struct.Menubar.html#method.build) | Takes a `menubar::Model` and a handler that receives the menu’s index and the path of the chosen row. |

## Styling

The open menu’s label is raised like a selected tab. Sizes are in `metrics.menubar`.

## Accessibility

The bar has one Tab stop. While a menu is open, the left and right arrows and the pointer move to its neighbors.
