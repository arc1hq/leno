## API reference

Persist one [`Toasts`](./api/leno_rune/toast/struct.Toasts.html) per window in app state and mount one [`Toaster`](./api/leno_rune_ui/toast/struct.Toaster.html) last inside [`overlay::root`](./api/leno_rune/overlay/fn.root.html).

| Call | Effect |
| --- | --- |
| [`Toasts::add`](./api/leno_rune/toast/struct.Toasts.html#method.add) | Shows a toast and returns its ID. An open toast with the same ID is replaced in place. |
| [`Toasts::loading`](./api/leno_rune/toast/struct.Toasts.html#method.loading) | Shows a toast that stays until [`settle`](./api/leno_rune/toast/struct.Toasts.html#method.settle) replaces it with the outcome. |
| [`Toasts::update`](./api/leno_rune/toast/struct.Toasts.html#method.update) | Changes an open toast. Its timer restarts only with a new timeout. |
| [`Toasts::poll`](./api/leno_rune/toast/struct.Toasts.html#method.poll) | Closes due toasts. Call it from Rune’s poll hook, or they never close. |
| [`Toasts::jump`](./api/leno_rune/toast/struct.Toasts.html#method.jump) | Moves focus to the front toast on F6. Call it from `App::on_key_capture`. |
| [`Toasts::window`](./api/leno_rune/toast/struct.Toasts.html#method.window) | Pauses timers in the background. Call it from `App::on_focus`. |
| [`Toast::timeout`](./api/leno_rune/toast/struct.Toast.html#method.timeout) | Sets the seconds before it closes. The default is 5, and 0 keeps it open. |
| [`Toaster::on_action`](./api/leno_rune_ui/toast/struct.Toaster.html#method.on_action) | Handles a toast’s button. Close the toast there if it is done. |

## Styling

Three toasts show at once and collapse behind the front one. Hover or focus fans them out. [`Toaster::lift`](./api/leno_rune_ui/toast/struct.Toaster.html#method.lift) raises the stack.

## Accessibility

New toasts are announced politely, or at once with `Priority::High`. Timers wait during hover and focus. A modal dialog blocks the toasts above it.
