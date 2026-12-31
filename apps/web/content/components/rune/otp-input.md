## API reference

| Call | Effect |
| --- | --- |
| [`OtpInput::new`](./api/leno_rune_ui/otp_input/struct.OtpInput.html#method.new) | Takes a key and an accessible name. |
| [`length`](./api/leno_rune_ui/otp_input/struct.OtpInput.html#method.length) | Sets the number of characters. The default is 6. |
| [`kind`](./api/leno_rune_ui/otp_input/struct.OtpInput.html#method.kind) | Accepts digits, letters or both. |
| [`split`](./api/leno_rune_ui/otp_input/struct.OtpInput.html#method.split) | Draws a dash after this many characters. |
| [`masked`](./api/leno_rune_ui/otp_input/struct.OtpInput.html#method.masked) | Hides the characters. |
| [`build`](./api/leno_rune_ui/otp_input/struct.OtpInput.html#method.build) | Takes an `otp_input::Model`, a way to reach it in your state and a handler. The handler hears of each change and of `Event::Complete` once the last box fills. |

## Styling

Boxes use the size in `sizes().slot`. Use `style_slot` to restyle them.

## Accessibility

The code is one text field, so a screen reader reads it whole and pasting fills every box.
