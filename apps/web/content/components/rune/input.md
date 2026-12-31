## API reference

[`Input::new(key, name)`](./api/leno_rune_ui/input/struct.Input.html#method.new) creates a single-line editor.

| Call | Effect |
| --- | --- |
| [`placeholder`](./api/leno_rune_ui/input/struct.Input.html#method.placeholder) | Shows a hint when empty. |
| [`clear`](./api/leno_rune_ui/input/struct.Input.html#method.clear) | Adds a named, keyed button when text is present. |
| [`status`](./api/leno_rune_ui/input/struct.Input.html#method.status) | Displays a politely announced message beside the label. |
| [`build`](./api/leno_rune_ui/input/struct.Input.html#method.build) | Takes the theme, editor, mutable accessor to that editor and handler. |

[`input::control`](./api/leno_rune/input/fn.control.html) sends [`InputEvent::Change`](./api/leno_rune_ui/input/enum.InputEvent.html#variant.Change) after updating the model, `Submit` on Return and `Focus(bool)` on focus changes.

## Styling

Limit the full-width field with `.max_w(248.0)`. Customize `field_hover`, `field_focus` and `field_ring` independently.

## Accessibility

Both the label and the clear button focus the editor.
