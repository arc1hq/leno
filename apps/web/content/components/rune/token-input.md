## API reference

| Call | Effect |
| --- | --- |
| [`TokenInput::new`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.new) | Takes a key and a label. |
| [`TokenInput::placeholder`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.placeholder) | Shows a hint while the text is empty. |
| [`TokenInput::rows`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.rows) | Wraps the text and shows this many lines. Without it the field has one line. |
| [`TokenInput::return_submits`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.return_submits) | Lets Enter submit a field with several lines. Shift+Enter still adds one. |
| [`TokenInput::icon`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.icon) | Draws a glyph before the label of each token, such as one for each kind. |
| [`TokenInput::bind`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.bind) | Connects the text to a [Trigger Menu](./components/rune/trigger-menu). |
| [`TokenInput::build`](./api/leno_rune_ui/token_input/struct.TokenInput.html#method.build) | Takes the theme, the editor, a way to reach it in your state and a handler. |
| [`Token::new`](./api/leno/behavior/token_text/struct.Token.html#method.new) | Takes a kind, an ID and a label. Kinds such as `person` and `tag` are up to you. |
| [`TokenText::encode`](./api/leno/behavior/token_text/struct.TokenText.html#method.encode) | Writes the text and its tokens as plain text to store. |
| [`TokenText::decode`](./api/leno/behavior/token_text/struct.TokenText.html#method.decode) | Reads that text back. |

Create the editor with `token_input::editor`, and read the text and its tokens with `token_input::value`. A Trigger Menu writes tokens with `Model::insert`.

## Styling

It looks like an [Input](./components/rune/input) with chips in the text. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

A token is one piece: an arrow key passes it in one step, and Backspace removes all of it. A screen reader reads its label as part of the text. Undo brings a removed token back.
