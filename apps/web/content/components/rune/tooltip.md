## API reference

Persist one [`tooltip::Model`](./api/leno_rune/tooltip/struct.Tooltip.html) per view in app state and mount the view under [`overlay::root`](./api/leno_rune/overlay/fn.root.html).

| Call | Effect |
| --- | --- |
| [`Tooltip::new`](./api/leno_rune_ui/tooltip/struct.Tooltip.html#method.new) | Takes the theme, the control’s key and the text. |
| [`shortcut`](./api/leno_rune_ui/tooltip/struct.Tooltip.html#method.shortcut) | Shows a key combination after the text. |
| [`side`](./api/leno_rune_ui/tooltip/struct.Tooltip.html#method.side) | Prefers a trigger edge. The default is the top. The bubble flips when it does not fit. |
| [`build`](./api/leno_rune_ui/tooltip/struct.Tooltip.html#method.build) | Wraps one control and binds the shared model. |
| [`Model::poll`](./api/leno_rune/tooltip/struct.Tooltip.html#method.poll) | Opens a hint after the pointer rests. Call it from Rune’s poll hook. |

A hint waits 600 ms for the pointer to rest. Keyboard focus opens it at once, and so does moving from a neighbor that shares the model.

## Styling

The bubble uses `tooltip` and `on_tooltip`. Text wraps at 320 logical pixels.

## Accessibility

The hint becomes the control’s accessible description. Focus stays on the control. Name icon buttons separately.
