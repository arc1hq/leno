## API reference

| Call | Effect |
| --- | --- |
| [`Composer::new`](./api/leno_gpui_ui/composer/struct.Composer.html#method.new) | Takes a key and an accessible name. Put a [`Field`](./components/gpui/field) around the composer to show a label. |
| [`Composer::placeholder`](./api/leno_gpui_ui/composer/struct.Composer.html#method.placeholder) | Shows a hint while the text is empty. |
| [`Composer::description`](./api/leno_gpui_ui/composer/struct.Composer.html#method.description) | Shows help under the box. |
| [`Composer::error`](./api/leno_gpui_ui/composer/struct.Composer.html#method.error) | Marks the box invalid and replaces the description. An empty string clears it. |
| [`Composer::max_rows`](./api/leno_gpui_ui/composer/struct.Composer.html#method.max_rows) | Sets how many lines show before the text scrolls. The default is 8. |
| [`Composer::enter_adds_line`](./api/leno_gpui_ui/composer/struct.Composer.html#method.enter_adds_line) | Lets Enter add a line. ⌘ Enter or Ctrl Enter then sends. |
| [`Composer::files`](./api/leno_gpui_ui/composer/struct.Composer.html#method.files) | Takes the [`Rules`](./api/leno/pattern/files/struct.Rules.html) for new files, the files your app holds and a handler. People can pick, drop or paste them. |
| [`Composer::on_remove`](./api/leno_gpui_ui/composer/struct.Composer.html#method.on_remove) | Adds a button that removes a file, by its key. |
| [`Composer::on_retry`](./api/leno_gpui_ui/composer/struct.Composer.html#method.on_retry) | Adds a button to failed files that uploads them again, by their key. |
| [`Composer::answering`](./api/leno_gpui_ui/composer/struct.Composer.html#method.answering) | Turns the send button into a stop button while your app answers. |
| [`Composer::start`](./api/leno_gpui_ui/composer/struct.Composer.html#method.start) | Adds a control of your own below the text. Disable it yourself when you disable the composer. |
| [`Composer::icon`](./api/leno_gpui_ui/composer/struct.Composer.html#method.icon) | Draws a glyph before each mention. |
| [`Composer::disabled`](./api/leno_gpui_ui/composer/struct.Composer.html#method.disabled) | Blocks typing, files and sending. |
| [`Composer::build`](./api/leno_gpui_ui/composer/struct.Composer.html#method.build) | Takes the theme, a `composer::Model` and the handler that sends. |

The handler gets the text with its mentions and returns whether your app takes it. The text clears only then. Nothing is sent while the message is empty, while your app answers, or while a file uploads or has failed. For mentions, make a [Trigger Menu](./components/gpui/trigger-menu) with `Model::editor`.

Your app keeps the files and uploads them. The files in this preview are made up, and the ones you add stay on your device: the page reads only their names, sizes and types. GPUI has no dialog for files in a browser, so this page adds one.

[GPUI bindings](./api/leno_gpui/composer/index.html)

## Styling

The box fills its container’s width and grows with the text. Change its spacing, the width of a file and the most lines in `metrics.composer`. Use `style_box`, `style_file` and `style_message` to restyle the parts.

## Accessibility

The send button says what it does now, also while it stops an answer. Files form a list, and each one tells its size and how far its upload is. Focus moves to the next file when one is removed.
