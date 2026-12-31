## API reference

| Call | Effect |
| --- | --- |
| [`Controls::button`](./api/leno_gpui_ui/controls/struct.Controls.html#method.button) | Pass an element ID, label, `ButtonKind` and click listener. Call `cx.notify()` after changing view state. |
| [`Controls::button_with_icon`](./api/leno_gpui_ui/controls/struct.Controls.html#method.button_with_icon) | Place a decorative element before the label. |
| [`Controls::button_with_trailing_icon`](./api/leno_gpui_ui/controls/struct.Controls.html#method.button_with_trailing_icon) | Place a decorative element after the label. |
| [`Controls::status`](./api/leno_gpui_ui/controls/struct.Controls.html#method.status) | Use `Status::Busy` to show a spinner and suppress repeat presses without losing focus. |
| [`Controls::button_size`](./api/leno_gpui_ui/controls/struct.Controls.html#method.button_size) | Override density with `Xs`, `Sm` or `Lg`. `Default` follows the view. |

[GPUI bindings](./api/leno_gpui/choices/index.html)

## Styling

Choose `Primary`, `Outline`, `Secondary`, `Ghost`, `Danger` or `Link`. Use `Trigger` for popups.

## Accessibility

The label supplies the accessible name. Disabled buttons leave the Tab order.
