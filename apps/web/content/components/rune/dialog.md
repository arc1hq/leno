## API reference

Keep [`Popup`](./api/leno_rune/popup/struct.Popup.html) in app state and wrap the full view in [`overlay::root`](./api/leno_rune/overlay/fn.root.html) for a window-wide backdrop.

| Call | Effect |
| --- | --- |
| [`dialog(id)`](./api/leno_rune_ui/dialog/fn.dialog.html) | Creates a modal that dismisses on outside presses by default. |
| [`Panel::new`](./api/leno_rune_ui/panel/struct.Panel.html#method.new) | Takes the theme, trigger label, title, description and close label. |
| [`content`](./api/leno_rune_ui/panel/struct.Panel.html#method.content) | Inserts an element between description and actions. |
| [`dialog`](./api/leno_rune_ui/panel/struct.Panel.html#method.dialog) | Binds the controller and its mutable accessor. |

## Styling

Width is 90% of available space, capped at 384 logical pixels. `media` frames a title glyph and `leading` adds a trigger icon.

## Accessibility

Focus stays in the named modal, starting on Close unless [`initial_focus`](./api/leno_rune/popup/struct.Popup.html#method.initial_focus) specifies a field key. Keep the trigger mounted for focus restoration.
