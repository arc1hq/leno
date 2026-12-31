## API reference

| Call | Effect |
| --- | --- |
| [`Combobox::new`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.new) | Takes a key and an accessible name. |
| [`Combobox::groups`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.groups) | Names the groups that rows refer to by number. |
| [`Combobox::placeholder`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.placeholder) | Shows a hint while the field is empty. |
| [`Combobox::empty`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.empty) | Sets the text shown when nothing matches. |
| [`Combobox::clear`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.clear) | Adds a button that removes every choice. |
| [`Combobox::build`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.build) | Takes an `Entity<Model>` and the rows. Subscribe to the model to hear about changes. |

[GPUI bindings](./api/leno_gpui/combobox/index.html)

## Styling

Chosen values become chips when several are allowed. Use `style_box`, `style_list`, `style_option` and `style_chip` to restyle the parts.

## Accessibility

Focus stays in the text while arrow keys move through the list. Each chip has a named remove button.
