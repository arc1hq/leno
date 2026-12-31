## API reference

| Call | Effect |
| --- | --- |
| [`Command::new`](./api/leno_rune_ui/command/struct.Command.html#method.new) | Takes a key and an accessible name. |
| [`placeholder`](./api/leno_rune_ui/command/struct.Command.html#method.placeholder) | Shows a hint while the field is empty. |
| [`groups`](./api/leno_rune_ui/command/struct.Command.html#method.groups) | Names the groups that items refer to by number. |
| [`Item::keywords`](./api/leno_rune_ui/command/struct.Item.html#method.keywords) | Adds words that match without being shown. |
| [`Item::keys`](./api/leno_rune_ui/command/struct.Item.html#method.keys) | Shows a shortcut at the end of the row. |
| [`CommandDialog::build`](./api/leno_rune_ui/command/struct.CommandDialog.html#method.build) | Shows the palette in a modal and closes it after a command runs. |

The best match comes first and typing always returns to the top. Keywords, initials and small typing mistakes match too. For nested pages, change the items when a command runs and go back when Backspace is pressed in an empty field. For results from a server, set `Matching::External` on the model.

## Styling

The field and the list are panels on a `soft` tray. Sizes are in `metrics.command`. The palette opens without motion.

## Accessibility

The best match is always highlighted, so Enter runs it. Shortcuts are only shown. Your app handles them.
