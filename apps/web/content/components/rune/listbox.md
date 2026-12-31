## API reference

| Call | Effect |
| --- | --- |
| [`Listbox::new`](./api/leno_rune_ui/listbox/struct.Listbox.html#method.new) | Takes a key and an accessible name. |
| [`groups`](./api/leno_rune_ui/listbox/struct.Listbox.html#method.groups) | Names the groups that rows refer to by number. |
| [`empty`](./api/leno_rune_ui/listbox/struct.Listbox.html#method.empty) | Sets the text shown when there are no rows. |
| [`disabled`](./api/leno_rune_ui/listbox/struct.Listbox.html#method.disabled) | Blocks the whole list. |
| [`build`](./api/leno_rune_ui/listbox/struct.Listbox.html#method.build) | Takes a `listbox::Model`, the rows and a handler. |

## Styling

The box grows to `metrics.list.height`, then scrolls. Use `style_list` and `style_option` to restyle the parts.

## Accessibility

The list has one Tab stop. In a single-choice list, arrow keys choose as they move. When several are allowed, they only move.
