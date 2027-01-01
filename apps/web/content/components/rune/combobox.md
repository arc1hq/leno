## API reference

| Call | Effect |
| --- | --- |
| [`Combobox::new`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.new) | Takes a key and an accessible name. |
| [`groups`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.groups) | Names the groups that rows refer to by number. |
| [`placeholder`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.placeholder) | Shows a hint while the field is empty. |
| [`empty`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.empty) | Sets the text shown when nothing matches. |
| [`loading`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.loading) | Sets the text for when options take a while to load. |
| [`failed`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.failed) | Sets the text for when they could not load, and the words of the row that tries again. |
| [`results`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.results) | Says to a screen reader how many options there are. |
| [`clear`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.clear) | Adds a button that removes every choice. |
| [`build`](./api/leno_rune_ui/combobox/struct.Combobox.html#method.build) | Takes a `combobox::Model`, the rows and a handler. |

Use `Model::single` for one choice and `Model::multiple` for several. The best match comes first. Matching ignores case and accents, takes initials such as `nf` for "New file" and forgives small typing mistakes. For rows that you match and order yourself, set `Matching::External` on the model.

To load options while people type, give the list a function that asks your server. Keep an [`AsyncOptions`](./api/leno_rune/async_options/struct.AsyncOptions.html) in your state and pass it to `Model::poll` from the app’s poll hook. It waits for a pause in the typing, drops answers that come too late, and asks for the next page near the end of the list. `loading` shows only when an answer takes a while. Rows of the last search stay until the next ones are there.

The server of this preview is made up. Search for “errors” to see a search fail once, and for a word such as “zebra” to see one without results. A loader runs on a thread of its own, so it can wait. In a browser nothing may wait, so there [`AsyncOptions::with_reply`](./api/leno_rune/async_options/struct.AsyncOptions.html#method.with_reply) starts the request and takes the answer later.

## Styling

Chosen values become chips when several are allowed. Use `style_box`, `style_list`, `style_option` and `style_chip` to restyle the parts.

## Accessibility

Focus stays in the text while arrow keys move through the list. Each chip has a named remove button.
