## API reference

| Call | Effect |
| --- | --- |
| [`Tooltip::new`](./api/leno_gpui_ui/tooltip/struct.Tooltip.html#method.new) | Pass the theme, a key unique among the model’s controls and the text. |
| [`Tooltip::shortcut`](./api/leno_gpui_ui/tooltip/struct.Tooltip.html#method.shortcut) | Show a key combination after the text. |
| [`Tooltip::side`](./api/leno_gpui_ui/tooltip/struct.Tooltip.html#method.side) | Prefer a trigger edge. The default is `TopCenter`. The bubble flips when it does not fit. |
| [`Tooltip::build`](./api/leno_gpui_ui/tooltip/struct.Tooltip.html#method.build) | Wrap one control. Share a `tooltip::Model` between neighbors so the next hint opens at once. |

[GPUI bindings](./api/leno_gpui/tooltip/index.html)

## Styling

The bubble uses `tooltip` and `on_tooltip`. Text wraps at 320 logical pixels.

## Accessibility

The hint becomes the button’s accessible description and replaces any other. Focus stays on the control. Name icon buttons separately.
