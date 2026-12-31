## API reference

| Call | Effect |
| --- | --- |
| [`ContextMenu::new`](./api/leno_rune_ui/context_menu/struct.ContextMenu.html#method.new) | Takes the theme and an accessible name. |
| [`leading`](./api/leno_rune_ui/context_menu/struct.ContextMenu.html#method.leading) | Draws an icon before each label. |
| [`width`](./api/leno_rune_ui/context_menu/struct.ContextMenu.html#method.width) | Sets the menu’s width. |
| [`build`](./api/leno_rune_ui/context_menu/struct.ContextMenu.html#method.build) | Takes the area, the menu’s `Dropdown`, where that is kept and a handler that receives the path of the chosen row. |

## Styling

The menu looks and works like [Dropdown](./components/rune/dropdown).

## Accessibility

The area takes a Tab stop so the keyboard can open the menu. A menu without a visible button is easy to miss, so offer the same actions elsewhere too.
