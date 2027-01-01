## API reference

| Call | Effect |
| --- | --- |
| [`Combobox::new`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.new) | Takes a key and an accessible name. |
| [`Combobox::groups`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.groups) | Names the groups that rows refer to by number. |
| [`Combobox::placeholder`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.placeholder) | Shows a hint while the field is empty. |
| [`Combobox::empty`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.empty) | Sets the text shown when nothing matches. |
| [`Combobox::loading`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.loading) | Sets the text for when options take a while to load. |
| [`Combobox::failed`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.failed) | Sets the text for when they could not load, and the words of the row that tries again. |
| [`Combobox::results`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.results) | Says to a screen reader how many options there are. |
| [`Combobox::clear`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.clear) | Adds a button that removes every choice. |
| [`Combobox::build`](./api/leno_gpui_ui/combobox/struct.Combobox.html#method.build) | Takes an `Entity<Model>` and the rows. Subscribe to the model to hear about changes. |

To load options while people type, give the list a function that asks your server. Keep an [`AsyncOptions`](./api/leno_gpui/async_options/struct.AsyncOptions.html) in an entity and pass it to `Model::set_source`. It waits for a pause in the typing, drops answers that come too late, and asks for the next page near the end of the list. `loading` shows only when an answer takes a while. Rows of the last search stay until the next ones are there.

The server of this preview is made up. Search for “errors” to see a search fail once, and for a word such as “zebra” to see one without results.

[GPUI bindings](./api/leno_gpui/combobox/index.html)

## Styling

Chosen values become chips when several are allowed. Use `style_box`, `style_list`, `style_option` and `style_chip` to restyle the parts.

## Accessibility

Focus stays in the text while arrow keys move through the list. Each chip has a named remove button.
