## API reference

| Call | Effect |
| --- | --- |
| [`OtpInput::new`](./api/leno_gpui_ui/otp_input/struct.OtpInput.html#method.new) | Takes a key and an accessible name. |
| [`OtpInput::length`](./api/leno_gpui_ui/otp_input/struct.OtpInput.html#method.length) | Sets the number of characters. The default is 6. |
| [`OtpInput::kind`](./api/leno_gpui_ui/otp_input/struct.OtpInput.html#method.kind) | Accepts digits, letters or both. |
| [`OtpInput::split`](./api/leno_gpui_ui/otp_input/struct.OtpInput.html#method.split) | Draws a dash after this many characters. |
| [`OtpInput::masked`](./api/leno_gpui_ui/otp_input/struct.OtpInput.html#method.masked) | Hides the characters. |
| [`OtpInput::build`](./api/leno_gpui_ui/otp_input/struct.OtpInput.html#method.build) | Takes an `Entity<Model>`. Subscribe to it to hear about changes and a complete code. |

[GPUI bindings](./api/leno_gpui/otp_input/index.html)

## Styling

Boxes use the size in `sizes().slot`. Use `style_slot` to restyle them.

## Accessibility

The code is one text field, so a screen reader reads it whole and pasting fills every box.
