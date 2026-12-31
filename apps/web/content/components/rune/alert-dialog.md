## API reference

Store [`Popup`](./api/leno_rune/popup/struct.Popup.html) in app state. Mount the view under [`overlay::root`](./api/leno_rune/overlay/fn.root.html).

| Call | Effect |
| --- | --- |
| [`alert_dialog(id)`](./api/leno_rune_ui/alert_dialog/fn.alert_dialog.html) | Ignores outside presses and focuses Cancel first. |
| [`Panel::new`](./api/leno_rune_ui/panel/struct.Panel.html#method.new) | Takes the theme, trigger label, question, consequence and cancel label. |
| [`disabled`](./api/leno_rune_ui/panel/struct.Panel.html#method.disabled) | Blocks the trigger. Open alerts remain dismissible. |
| [`alert_dialog`](./api/leno_rune_ui/panel/struct.Panel.html#method.alert_dialog) | Binds the controller, unique confirmation key, label and callback. The alert closes before the callback runs. |

## Styling

An outlined Cancel sits beside the danger action. Use `content` to identify the affected item.

## Accessibility

The title and description identify the `alertdialog`. If confirmation removes the trigger, redirect focus with `tx.focus_when_shown`.
