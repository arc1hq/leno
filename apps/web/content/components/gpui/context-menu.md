## API reference

| Call | Effect |
| --- | --- |
| [`ContextMenu::new`](./api/leno_gpui_ui/context_menu/struct.ContextMenu.html#method.new) | Takes the theme and an accessible name. |
| [`ContextMenu::leading`](./api/leno_gpui_ui/context_menu/struct.ContextMenu.html#method.leading) | Draws an icon before each label. |
| [`ContextMenu::width`](./api/leno_gpui_ui/context_menu/struct.ContextMenu.html#method.width) | Sets the menu’s width. |
| [`ContextMenu::build`](./api/leno_gpui_ui/context_menu/struct.ContextMenu.html#method.build) | Takes the area, the menu’s `Dropdown` and a handler that receives a `Selection`. |

[GPUI bindings](./api/leno_gpui/menu/index.html)

## Styling

The menu looks and works like [Dropdown](./components/gpui/dropdown).

## Accessibility

The area takes a Tab stop so the keyboard can open the menu. A menu without a visible button is easy to miss, so offer the same actions elsewhere too.
