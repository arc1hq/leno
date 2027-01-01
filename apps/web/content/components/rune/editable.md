## API reference

| Call | Effect |
| --- | --- |
| [`Editable::new`](./api/leno_rune_ui/editable/struct.Editable.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Editable::placeholder`](./api/leno_rune_ui/editable/struct.Editable.html#method.placeholder) | Shows while the text is empty. |
| [`Editable::font`](./api/leno_rune_ui/editable/struct.Editable.html#method.font) | Draws the text in another style, such as `TYPE.heading`. |
| [`Editable::error`](./api/leno_rune_ui/editable/struct.Editable.html#method.error) | Shows a message below. |
| [`Editable::pending`](./api/leno_rune_ui/editable/struct.Editable.html#method.pending) | Shows that the last text is being saved, and blocks editing until then. |
| [`Editable::disabled`](./api/leno_rune_ui/editable/struct.Editable.html#method.disabled) | Blocks editing. |
| [`Editable::density`](./api/leno_rune_ui/editable/struct.Editable.html#method.density) | Sets the density for this text. |
| [`Editable::style_box`](./api/leno_rune_ui/editable/struct.Editable.html#method.style_box) | Restyles the box. |
| [`Editable::build`](./api/leno_rune_ui/editable/struct.Editable.html#method.build) | Takes an `editable::Model`, the item and its text, a way to reach the model in your state, and a handler for its events. |

Pass each event to `Model::on` with a check that can refuse a text. It returns a `Save` with the item and its new text. One model serves any number of texts, and only one is open at a time. People open a text with a double click or from the keyboard.

## Styling

The text and its field share one box, so nothing moves when the field opens. Use `font` to change the text, and `style_box` to restyle the box. Longer texts are cut off at the end of the line.

## Accessibility

The text is a text field that says it can be edited. Focus returns to it after saving or canceling. A refused text keeps its field open, with the reason read out.
