## API reference

Keep one [`Model`](./api/leno_rune_ui/select/struct.Model.html) per field. Mount the form under [`overlay::root`](./api/leno_rune/overlay/fn.root.html).

| Call | Effect |
| --- | --- |
| [`Select::new(id, name)`](./api/leno_rune_ui/select/struct.Select.html#method.new) | Sets a stable field ID and accessible name. |
| [`build`](./api/leno_rune_ui/select/struct.Select.html#method.build) | Takes the theme, model, items and handler. Mark at most one item `chosen`. |
| [`update`](./api/leno_rune_ui/select/fn.update.html) | Requires the same ID and item order. Commit only `Some(index)`. |
| [`reconcile`](./api/leno_rune_ui/select/fn.reconcile.html) | Tracks the highlight by unique key after filtering or sorting. |

When disabling an open field, [close the model](./api/leno_rune/select/struct.Select.html#method.close). `disabled` hides the list without resetting the model.

## Styling

`width` sizes both trigger and list. Defaults are 216 logical pixels or 188 in compact mode. Lists scroll after eight items. `placeholder` covers empty selections.

## Accessibility

The [combobox trigger](./api/leno_rune/select/fn.trigger.html) retains focus and identifies the active option. The checkmark tracks the committed choice.
