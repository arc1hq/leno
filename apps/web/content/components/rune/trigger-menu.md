## API reference

| Call | Effect |
| --- | --- |
| [`Model::new`](./api/leno_rune/trigger_menu/struct.Model.html#method.new) | Takes a rule for each trigger. |
| [`Rule::boundary`](./api/leno/behavior/trigger/struct.Rule.html#method.boundary) | Says where the trigger works. With `Boundary::Start` it works only at the start of the text. |
| [`Model::active`](./api/leno_rune/trigger_menu/struct.Model.html#method.active) | Returns the trigger at the caret and what was typed after it. Its `rule` says which items to pass. |
| [`Model::insert`](./api/leno_rune/trigger_menu/struct.Model.html#method.insert) | Writes text or a token in place of the trigger. Leave it out to run a command instead. |
| [`TriggerMenu::new`](./api/leno_rune_ui/trigger_menu/struct.TriggerMenu.html#method.new) | Takes a key and an accessible name. |
| [`Item::new`](./api/leno_rune_ui/trigger_menu/struct.Item.html#method.new) | Takes a key and the text of a suggestion. |
| [`Item::keywords`](./api/leno_rune_ui/trigger_menu/struct.Item.html#method.keywords) | Adds words that match without being shown. |
| [`Item::description`](./api/leno_rune_ui/trigger_menu/struct.Item.html#method.description) | Shows short text at the end of the row. |
| [`Item::icon`](./api/leno_rune_ui/trigger_menu/struct.Item.html#method.icon) | Draws a symbol before the text. |
| [`Item::enabled`](./api/leno_rune_ui/trigger_menu/struct.Item.html#method.enabled) | Shows the row without letting people pick it, when `false`. |
| [`TriggerMenu::groups`](./api/leno_rune_ui/trigger_menu/struct.TriggerMenu.html#method.groups) | Names the groups that items refer to by number. |
| [`TriggerMenu::empty`](./api/leno_rune_ui/trigger_menu/struct.TriggerMenu.html#method.empty) | Sets the text shown when nothing matches. With an empty text the list hides. |
| [`TriggerMenu::field`](./api/leno_rune_ui/trigger_menu/struct.TriggerMenu.html#method.field) | Returns what to pass to `bind` of an Input, a Textarea, a Token Input or a Composer. |
| [`TriggerMenu::build`](./api/leno_rune_ui/trigger_menu/struct.TriggerMenu.html#method.build) | Draws the list at the caret. Put it inside `overlay::root`, and pass what `Cx::caret` returns for the field. |

The best match comes first. Keywords, initials and small typing mistakes match too. For rows from a server, set `Matching::External` on the model.

## Styling

The list opens below the caret, or above it where there is more room. Set its width with `width`, and use `style_list` and `style_option` to restyle the parts.

## Accessibility

Focus stays in the text while arrow keys move through the list. The best match is highlighted, so Enter picks it. Escape closes the list and keeps the text.
