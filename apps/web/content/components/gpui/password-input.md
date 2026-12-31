## API reference

| Call | Effect |
| --- | --- |
| [`PasswordInput::new`](./api/leno_gpui_ui/password_input/struct.PasswordInput.html#method.new) | Takes a key and an accessible name. |
| [`PasswordInput::description`](./api/leno_gpui_ui/password_input/struct.PasswordInput.html#method.description) | Adds help below the field. |
| [`PasswordInput::error`](./api/leno_gpui_ui/password_input/struct.PasswordInput.html#method.error) | Marks the field invalid and replaces the description. |
| [`PasswordInput::required`](./api/leno_gpui_ui/password_input/struct.PasswordInput.html#method.required) | Marks the field as required. |
| [`PasswordInput::build`](./api/leno_gpui_ui/password_input/struct.PasswordInput.html#method.build) | Takes whether the text shows and a handler for the eye button. |

[GPUI bindings](./api/leno_gpui/input/index.html)

## Styling

It looks like an [Input](./components/gpui/input) with a button at the trailing end. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

Hidden text is never exposed to assistive technology and cannot be copied. The button says what it will do, and pressing it leaves focus in the field.
