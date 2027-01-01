## API reference

| Call | Effect |
| --- | --- |
| [`FileInput::new`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.new) | Takes a key and a label. |
| [`FileInput::description`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.description) | Shows help under the field, such as which files fit. |
| [`FileInput::error`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.error) | Marks the field invalid and shows why, such as the reason a file was refused. |
| [`FileInput::rules`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.rules) | Sets which files to take. The default is one file of any type and size. |
| [`Rules::accept`](./api/leno/pattern/files/struct.Rules.html#method.accept) | Takes types such as `.pdf`, `image/png` or `image/*`, separated by commas. |
| [`Rules::multiple`](./api/leno/pattern/files/struct.Rules.html#method.multiple) | Takes several files. Without it a new file replaces the old one. |
| [`Rules::max_size`](./api/leno/pattern/files/struct.Rules.html#method.max_size) | Sets the largest size, in bytes. |
| [`FileInput::files`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.files) | Takes the files your app holds, in order. |
| [`FileItem::progress`](./api/leno_gpui_ui/file_input/struct.FileItem.html#method.progress) | Shows how much of a file is uploaded, from 0 to 100, or `None` while that is unknown. |
| [`FileItem::failed`](./api/leno_gpui_ui/file_input/struct.FileItem.html#method.failed) | Shows why an upload failed. |
| [`FileItem::preview`](./api/leno_gpui_ui/file_input/struct.FileItem.html#method.preview) | Shows a picture in place of the symbol. |
| [`FileInput::on_remove`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.on_remove) | Adds a button that removes a file, by its key. |
| [`FileInput::on_retry`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.on_retry) | Adds a button to failed files that uploads them again, by their key. |
| [`FileInput::prompt`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.prompt) | Replaces the text in the drop area. |
| [`FileInput::build`](./api/leno_gpui_ui/file_input/struct.FileInput.html#method.build) | Takes the theme, a `file_input::Model` and a handler. The handler gets the files that fit, and the others with a reason. |

Your app keeps the files and uploads them. This preview uploads nothing: a clock moves the bars. The files you pick or drop stay on your device, and the page reads only their names, sizes and types. GPUI has no dialog for files in a browser, so this page adds one.

[GPUI bindings](./api/leno_gpui/file_input/index.html)

## Styling

The field fills its container’s width. Use `style_box` for the drop area, `style_file` for each file, and `style_label` and `style_message` for the text.

## Accessibility

A button inside the drop area opens the dialog, so the field works without a pointer. Files form a list, and each one tells its size and how far its upload is. A refused file is read out with the reason. Focus moves to the next file when one is removed.
