## API reference

| Call | Effect |
| --- | --- |
| [`Input::build`](./api/leno_gpui_ui/input/struct.Input.html#method.build) | Reuse one `Entity<Editor>` per field. Subscribe to `Change`, `Focus` and `Submit` on that entity. |
| [`Editor::text`](./api/leno_gpui_ui/input/struct.Editor.html#method.text) | Read committed text with `editor.read(cx).text()`. |
| [`Input::clear`](./api/leno_gpui_ui/input/struct.Input.html#method.clear) | Pass a stable key and accessible name. The clear action appears on nonempty editable fields. |
| [`Input::status`](./api/leno_gpui_ui/input/struct.Input.html#method.status) | Show a short message beside the label. |
| [`Input::read_only`](./api/leno_gpui_ui/input/struct.Input.html#method.read_only) | Keep focus, selection and copying available while blocking edits. |

[GPUI bindings](./api/leno_gpui/input/index.html)

## Styling

A focused border takes precedence over hover.

## Accessibility

Give the field a label even when a placeholder is visible.
