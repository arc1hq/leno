## API reference

[`Field::new(key, name)`](./api/leno_rune_ui/field/struct.Field.html#method.new) labels the control with the same key. `Input` and `Textarea` already include a field.

| Call | Effect |
| --- | --- |
| [`description`](./api/leno_rune_ui/field/struct.Field.html#method.description) | Shows help below the control. |
| [`error`](./api/leno_rune_ui/field/struct.Field.html#method.error) | Replaces the description with an announced message. Pass the same text to [`Select::error`](./api/leno_rune_ui/select/struct.Select.html#method.error) to mark its trigger. |
| [`required`](./api/leno_rune_ui/field/struct.Field.html#method.required) | Adds an asterisk to the label and exposes the required state. |
| [`disabled`](./api/leno_rune_ui/field/struct.Field.html#method.disabled) | Dims the text and ignores label presses. Disable the control separately. |
| [`build`](./api/leno_rune_ui/field/struct.Field.html#method.build) | Takes the theme and the control. |

[`field::Form`](./api/leno/pattern/field/struct.Form.html) decides when an error shows and which field to focus after a failed submit.

## Styling

Messages wrap below the control. Use `error` for the text and `field_error` with `field_error_ring` for a control’s border and halo.

## Accessibility

The field is a named group described by its message. Pressing the label focuses the control.
