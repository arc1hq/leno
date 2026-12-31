## API reference

| Call | Effect |
| --- | --- |
| [`Combobox::new`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.new) | Takes a key and an accessible name. |
| [`groups`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.groups) | Names the groups that rows refer to by number. |
| [`placeholder`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.placeholder) | Shows a hint while the field is empty. |
| [`empty`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.empty) | Sets the text shown when nothing matches. |
| [`clear`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.clear) | Adds a button that removes every choice. |
| [`build`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.build) | Takes a `combobox::Model`, the rows and a handler. |

Use `Model::single` for one choice and `Model::multiple` for several. The best match comes first. Matching ignores case and accents, takes initials such as `nf` for "New file" and forgives small typing mistakes. For rows from a server, set `Matching::External` on the model.

## Styling

Chosen values become chips when several are allowed. Use `style_box`, `style_list`, `style_option` and `style_chip` to restyle the parts.

## Accessibility

Focus stays in the text while arrow keys move through the list. Each chip has a named remove button.
