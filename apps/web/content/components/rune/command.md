## API reference

| Call | Effect |
| --- | --- |
| [`Command::new`](./api/leno_rune_ui/command/struct.Command.html#method.new) | Takes a key and an accessible name. |
| [`placeholder`](./api/leno_rune_ui/command/struct.Command.html#method.placeholder) | Shows a hint while the field is empty. |
| [`groups`](./api/leno_rune_ui/command/struct.Command.html#method.groups) | Names the groups that items refer to by number. |
| [`empty`](./api/leno_rune_ui/command/struct.Command.html#method.empty) | Sets the text shown when nothing matches. |
| [`loading`](./api/leno_rune_ui/command/struct.Command.html#method.loading) | Sets the text for when commands take a while to load. |
| [`failed`](./api/leno_rune_ui/command/struct.Command.html#method.failed) | Sets the text for when they could not load, and the words of the row that tries again. |
| [`results`](./api/leno_rune_ui/command/struct.Command.html#method.results) | Says to a screen reader how many commands there are. |
| [`Item::keywords`](./api/leno_rune_ui/command/struct.Item.html#method.keywords) | Adds words that match without being shown. |
| [`Item::keys`](./api/leno_rune_ui/command/struct.Item.html#method.keys) | Shows a shortcut at the end of the row. |
| [`CommandDialog::build`](./api/leno_rune_ui/command/struct.CommandDialog.html#method.build) | Shows the palette in a modal and closes it after a command runs. |

The best match comes first and typing always returns to the top. Keywords, initials and small typing mistakes match too. For nested pages, change the items when a command runs and go back when Backspace is pressed in an empty field.

To load commands while people type, give the list a function that asks your server. Keep an [`AsyncOptions`](./api/leno_rune/async_options/struct.AsyncOptions.html) in your state and pass it to `Model::poll` from the app’s poll hook. It waits for a pause in the typing, drops answers that come too late, and asks for the next page near the end of the list. [Combobox](./components/rune/combobox#options-from-a-server) shows how, with code.

## Styling

The field and the list are panels on a `soft` tray. Sizes are in `metrics.command`. The palette opens without motion.

## Accessibility

The best match is always highlighted, so Enter runs it. Shortcuts are only shown. Your app handles them.
