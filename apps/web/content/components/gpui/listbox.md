## API reference

| Call | Effect |
| --- | --- |
| [`Listbox::new`](./api/leno_gpui_ui/listbox/struct.Listbox.html#method.new) | Takes a key and an accessible name. |
| [`Listbox::groups`](./api/leno_gpui_ui/listbox/struct.Listbox.html#method.groups) | Names the groups that rows refer to by number. |
| [`Listbox::empty`](./api/leno_gpui_ui/listbox/struct.Listbox.html#method.empty) | Sets the text shown when there are no rows. |
| [`Listbox::disabled`](./api/leno_gpui_ui/listbox/struct.Listbox.html#method.disabled) | Blocks the whole list. |
| [`Listbox::build`](./api/leno_gpui_ui/listbox/struct.Listbox.html#method.build) | Takes a `listbox::Model`, the rows and a handler. |

[GPUI bindings](./api/leno_gpui/listbox/index.html)

## Styling

The box grows to `metrics.list.height`, then scrolls. Use `style_list` and `style_option` to restyle the parts.

## Accessibility

The list has one Tab stop. In a single-choice list, arrow keys choose as they move. When several are allowed, they only move.
