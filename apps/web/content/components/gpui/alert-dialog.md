## API reference

| Call | Effect |
| --- | --- |
| [`Popup::alert_dialog`](./api/leno_gpui_ui/panel/struct.Popup.html#method.alert_dialog) | Keep the alert in the view. Backdrop presses leave it open. |
| [`Panel::confirm`](./api/leno_gpui_ui/panel/struct.Panel.html#method.confirm) | Pass the action label and handler. Only confirmation runs the handler, after dismissal. |
| [`Panel::disabled`](./api/leno_gpui_ui/panel/struct.Panel.html#method.disabled) | Block the trigger while keeping an open alert dismissible. |
| [`Panel::build`](./api/leno_gpui_ui/panel/struct.Panel.html#method.build) | Bind the trigger and panel to the stored alert. |

[GPUI bindings](./api/leno_gpui/panels/index.html)

## Styling

The confirmation action uses the danger palette. The ordinary close action acts as Cancel.

## Accessibility

Focus begins on Cancel by default. Escape closes the prompt without confirming.
