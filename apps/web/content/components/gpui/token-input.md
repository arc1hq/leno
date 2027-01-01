## API reference

| Call | Effect |
| --- | --- |
| [`TokenInput::new`](./api/leno_gpui_ui/token_input/struct.TokenInput.html#method.new) | Takes a key and a label. |
| [`TokenInput::placeholder`](./api/leno_gpui_ui/token_input/struct.TokenInput.html#method.placeholder) | Shows a hint while the text is empty. |
| [`TokenInput::rows`](./api/leno_gpui_ui/token_input/struct.TokenInput.html#method.rows) | Sets the number of visible lines for an editor from `Editor::multiline`. |
| [`TokenInput::read_only`](./api/leno_gpui_ui/token_input/struct.TokenInput.html#method.read_only) | Keeps focus, selection and copying while blocking edits. |
| [`TokenInput::icon`](./api/leno_gpui_ui/token_input/struct.TokenInput.html#method.icon) | Draws a glyph before the label of each token, such as one for each kind. |
| [`TokenInput::build`](./api/leno_gpui_ui/token_input/struct.TokenInput.html#method.build) | Takes the theme and an `Entity<Editor>`. Subscribe to it for changes. |
| [`Token::new`](./api/leno/behavior/token_text/struct.Token.html#method.new) | Takes a kind, an ID and a label. Kinds such as `person` and `tag` are up to you. |
| [`TokenText::encode`](./api/leno/behavior/token_text/struct.TokenText.html#method.encode) | Writes the text and its tokens as plain text to store. |
| [`TokenText::decode`](./api/leno/behavior/token_text/struct.TokenText.html#method.decode) | Reads that text back. |

Read the text and its tokens with `Editor::value`, and change them with `Editor::set_value`. A [Trigger Menu](./components/gpui/trigger-menu) writes tokens with `Model::insert`.

[GPUI bindings](./api/leno_gpui/input/index.html)

## Styling

It looks like an [Input](./components/gpui/input) with chips in the text. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

A token is one piece: an arrow key passes it in one step, and Backspace removes all of it. A screen reader reads its label as part of the text. Undo brings a removed token back.
