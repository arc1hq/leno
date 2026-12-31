## API reference

| Call | Effect |
| --- | --- |
| [`Textarea::build`](./api/leno_gpui_ui/textarea/struct.Textarea.html#method.build) | Pass an editor created with `Editor::multiline` and keep it in the view. Subscribe to it for `Change`, `Focus` and `Submit`. |
| [`Editor::multiline`](./api/leno_gpui_ui/input/struct.Editor.html#method.multiline) | Keep line breaks and wrap to the width of the field. `Editor::new` stays on one line. |
| [`Textarea::rows`](./api/leno_gpui_ui/textarea/struct.Textarea.html#method.rows) | Set the number of visible lines. The default is 3. Longer text scrolls. |
| [`Textarea::error`](./api/leno_gpui_ui/textarea/struct.Textarea.html#method.error) | Mark the field invalid and replace the description. An empty string clears it. |
| [`Textarea::read_only`](./api/leno_gpui_ui/textarea/struct.Textarea.html#method.read_only) | Keep focus, selection and copying available while blocking edits. |

[GPUI bindings](./api/leno_gpui/input/index.html)

## Styling

One row matches the height of an input at the same density. Each extra row adds one line.

## Accessibility

The description, the error and the required state are part of the editor’s accessible description. Tab leaves the editor.
