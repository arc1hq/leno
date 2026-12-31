## API reference

| Call | Effect |
| --- | --- |
| [`Toasts::add`](./api/leno_gpui_ui/toast/struct.Toasts.html#method.add) | Show a toast and get its ID. An open toast with the same ID is replaced in place. |
| [`Toasts::loading`](./api/leno_gpui_ui/toast/struct.Toasts.html#method.loading) | Show a toast that stays until `settle` replaces it with the outcome. |
| [`Toasts::update`](./api/leno_gpui_ui/toast/struct.Toasts.html#method.update) | Change an open toast. Its timer restarts only with a new timeout. |
| [`Toast::timeout`](./api/leno_gpui_ui/toast/struct.Toast.html#method.timeout) | Set the seconds before it closes. The default is 5, and 0 keeps it open. |
| [`Toast::action`](./api/leno_gpui_ui/toast/struct.Toast.html#method.action) | Add one button. Handle it with `Toaster::on_action`. |
| [`Toaster::build`](./api/leno_gpui_ui/toast/struct.Toaster.html#method.build) | Mount one per window as a child of the root element. |

[GPUI bindings](./api/leno_gpui/toast/index.html)

## Styling

Three toasts show at once and collapse behind the front one. Hover or focus fans them out. `Toaster::lift` raises the stack.

## Accessibility

New toasts are announced politely, or at once with `Priority::High`. Timers wait during hover, focus and while the window is in the background.
