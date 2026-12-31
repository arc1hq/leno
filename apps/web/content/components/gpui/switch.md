## API reference

| Call | Effect |
| --- | --- |
| [`Controls::switch`](./api/leno_gpui_ui/controls/struct.Controls.html#method.switch) | Pass the current boolean. Assign `*next` in the listener and call `cx.notify()` to commit. Return early to reject. |
| [`Controls::status`](./api/leno_gpui_ui/controls/struct.Controls.html#method.status) | Use `Status::ReadOnly` to keep the switch focusable while blocking changes. |
| [`Controls::disabled`](./api/leno_gpui_ui/controls/struct.Controls.html#method.disabled) | Remove the switch from keyboard traversal and block changes. |

[GPUI bindings](./api/leno_gpui/choices/index.html)

## Styling

The thumb uses the view motion scale. The track changes from `well` to `accent`.

## Accessibility

Keep the label stable. The switch reports its toggled state.
