## API reference

[`Textarea::new(key, name)`](./api/leno_rune_ui/textarea/struct.Textarea.html#method.new) creates a multi-line editor.

| Call | Effect |
| --- | --- |
| [`rows`](./api/leno_rune_ui/textarea/struct.Textarea.html#method.rows) | Sets the number of visible lines. The default is 3. Longer text scrolls. |
| [`description`](./api/leno_rune_ui/textarea/struct.Textarea.html#method.description) | Shows help below the editor. |
| [`error`](./api/leno_rune_ui/textarea/struct.Textarea.html#method.error) | Marks the editor invalid and replaces the description. An empty string clears it. |
| [`required`](./api/leno_rune_ui/textarea/struct.Textarea.html#method.required) | Adds an asterisk to the label and exposes the required state. |
| [`build`](./api/leno_rune_ui/textarea/struct.Textarea.html#method.build) | Takes the theme, editor, mutable accessor to that editor and handler. |

[`input::textarea`](./api/leno_rune/input/fn.textarea.html) sends the same [`InputEvent`](./api/leno_rune_ui/input/enum.InputEvent.html) values as an input. Return inserts a line, so `Submit` needs Command on macOS or Ctrl elsewhere.

## Styling

One row matches the height of an input at the same density. Each extra row adds one line. Limit the full-width field with `.max_w(320.0)`.

## Accessibility

The label, message, invalid state and required state are attached to the editor. Tab leaves the editor.
