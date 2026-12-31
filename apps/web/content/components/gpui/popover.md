## API reference

| Call | Effect |
| --- | --- |
| [`Popup::popover`](./api/leno_gpui_ui/panel/struct.Popup.html#method.popover) | Keep one popup per trigger. The default anchor centers the panel 4 logical pixels below the trigger. |
| [`Popup::set_placement`](./api/leno_gpui_ui/panel/struct.Popup.html#method.set_placement) | Set the trigger edge and gap. |
| [`Panel::content`](./api/leno_gpui_ui/panel/struct.Panel.html#method.content) | Insert a custom element between the description and actions. |
| [`Panel::build`](./api/leno_gpui_ui/panel/struct.Panel.html#method.build) | Bind the trigger and panel to the stored popup. |

[GPUI bindings](./api/leno_gpui/panels/index.html)

## Styling

The panel follows its trigger and flips at the viewport edge.

## Accessibility

This panel is nonmodal. Escape returns focus to the trigger.
