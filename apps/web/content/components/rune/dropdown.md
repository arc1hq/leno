## API reference

Create a [`Dropdown`](./api/leno_rune/dropdown/struct.Dropdown.html) with [`dropdown(id, rows)`](./api/leno_rune_ui/dropdown/fn.dropdown.html) and mount under [`overlay::root`](./api/leno_rune/overlay/fn.root.html).

| Call | Effect |
| --- | --- |
| [`Menu::new(theme, name)`](./api/leno_rune_ui/dropdown/struct.Menu.html#method.new) | Names the menu. `value` sets the trigger text. |
| [`view`](./api/leno_rune_ui/dropdown/struct.Menu.html#method.view) | Binds the controller. The callback receives a row path. `[1, 0]` selects the second row’s first child. |
| [`Row::close_on_click`](./api/leno_rune/dropdown/struct.Row.html#method.close_on_click) | Actions close by default. Set `true` to also close on checkbox or radio selection. |
| [`controlled(true)`](./api/leno_rune/dropdown/struct.Dropdown.html#method.controlled) | Defers checked changes until `accept(path)`. |

Use `Row::separator()` between independent radio groups.

## Styling

`width` sizes the trigger and every menu level. `compact(true)` shortens rows. `leading` receives the displayed label to draw a matching icon.

## Accessibility

The focused menu reports the active row. `Row::checkbox` and `Row::radio` expose checked state. Hide decorative glyphs with `a11y_hidden()`.
