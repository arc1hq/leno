## API reference

| Call | Effect |
| --- | --- |
| [`Menu::build`](./api/leno_gpui_ui/dropdown/struct.Menu.html#method.build) | Keep one `Dropdown` in the view. A `Selection::path` of `[1, 0]` identifies the first child of the second row. |
| [`Dropdown::controlled`](./api/leno_gpui_ui/dropdown/struct.Dropdown.html#method.controlled) | Pass `true` to defer checked state updates until approval. |
| [`Dropdown::accept`](./api/leno_gpui_ui/dropdown/struct.Dropdown.html#method.accept) | Apply an approved path once. Resolve indices to application keys before starting asynchronous work. |
| [`Dropdown::replace_rows`](./api/leno_gpui_ui/dropdown/struct.Dropdown.html#method.replace_rows) | Close the menu and replace its row tree. Old paths may now point to other actions. |

[GPUI bindings](./api/leno_gpui/menu/index.html)

## Styling

Set `width` on the menu. The panel flips or shifts at window edges.

## Accessibility

Escape closes one level. Use `rtl(true)` to reverse submenu placement and the horizontal arrow keys.
