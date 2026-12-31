## API reference

| Call | Effect |
| --- | --- |
| [`Field::new`](./api/leno_gpui_ui/field/struct.Field.html#method.new) | Pass a key for the parts and the visible label. |
| [`Field::error`](./api/leno_gpui_ui/field/struct.Field.html#method.error) | Replace the description with an announced message. Pass the same text to `Select::error` to mark its trigger. |
| [`Field::required`](./api/leno_gpui_ui/field/struct.Field.html#method.required) | Add an asterisk to the label. |
| [`Field::focus`](./api/leno_gpui_ui/field/struct.Field.html#method.focus) | Pass the control’s focus handle so that clicking the label focuses it. |
| [`Field::disabled`](./api/leno_gpui_ui/field/struct.Field.html#method.disabled) | Dim the text and ignore label clicks. Disable the control separately. |
| [`Field::build`](./api/leno_gpui_ui/field/struct.Field.html#method.build) | Place a control between the label and its message. `Input` and `Textarea` already include a field. |

[GPUI bindings](./api/leno_gpui/input/index.html)

## Styling

Messages wrap below the control. Use `error` for the text and `field_error` with `field_error_ring` for a control’s border and halo.

## Accessibility

The field is a named group. GPUI has no invalid or required state, so both are spoken as part of the description.
