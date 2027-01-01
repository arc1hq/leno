## API reference

| Call | Effect |
| --- | --- |
| [`Command::new`](./api/leno_gpui_ui/command/struct.Command.html#method.new) | Takes a key and an accessible name. |
| [`Command::placeholder`](./api/leno_gpui_ui/command/struct.Command.html#method.placeholder) | Shows a hint while the field is empty. |
| [`Command::groups`](./api/leno_gpui_ui/command/struct.Command.html#method.groups) | Names the groups that items refer to by number. |
| [`Command::empty`](./api/leno_gpui_ui/command/struct.Command.html#method.empty) | Sets the text shown when nothing matches. |
| [`Command::loading`](./api/leno_gpui_ui/command/struct.Command.html#method.loading) | Sets the text for when commands take a while to load. |
| [`Command::failed`](./api/leno_gpui_ui/command/struct.Command.html#method.failed) | Sets the text for when they could not load, and the words of the row that tries again. |
| [`Command::results`](./api/leno_gpui_ui/command/struct.Command.html#method.results) | Says to a screen reader how many commands there are. |
| [`Item::keywords`](./api/leno_gpui_ui/command/struct.Item.html#method.keywords) | Adds words that match without being shown. |
| [`Item::keys`](./api/leno_gpui_ui/command/struct.Item.html#method.keys) | Shows a shortcut at the end of the row. |
| [`CommandDialog::build`](./api/leno_gpui_ui/command/struct.CommandDialog.html#method.build) | Shows the palette in a modal and closes it after a command runs. |

To load commands while people type, give the list a function that asks your server. Keep an [`AsyncOptions`](./api/leno_gpui/async_options/struct.AsyncOptions.html) in an entity and pass it to `Model::set_source`. It waits for a pause in the typing, drops answers that come too late, and asks for the next page near the end of the list. [Combobox](./components/gpui/combobox#options-from-a-server) shows how, with code.

[GPUI bindings](./api/leno_gpui/command/index.html)

## Styling

The field and the list are panels on a `soft` tray. Sizes are in `metrics.command`. The palette opens without motion.

## Accessibility

The best match is always highlighted, so Enter runs it. Shortcuts are only shown. Your app handles them.
