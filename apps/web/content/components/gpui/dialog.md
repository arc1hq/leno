## API reference

| Call | Effect |
| --- | --- |
| [`Popup::dialog`](./api/leno_gpui_ui/panel/struct.Popup.html#method.dialog) | Keep the modal popup in the view. A press must start and end on the backdrop to dismiss it. |
| [`Panel::content`](./api/leno_gpui_ui/panel/struct.Panel.html#method.content) | Insert a custom element between the description and actions. |
| [`Popup::set_initial_focus`](./api/leno_gpui_ui/panel/struct.Popup.html#method.set_initial_focus) | Pass a child focus handle to override the default close action. |
| [`Panel::build`](./api/leno_gpui_ui/panel/struct.Panel.html#method.build) | Bind the trigger and panel to the stored popup. |

[GPUI bindings](./api/leno_gpui/panels/index.html)

## Styling

The body scrolls inside the available window height.

## Accessibility

Focus stays inside the dialog and returns to the trigger on close.
