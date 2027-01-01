The app holds the files and uploads them. The field checks each new file against its rules, and passes on the ones that fit and the reason for the others.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{FileInput, FileItem, file_input::{Chosen, Model, Picked, Rules}, theme};

struct Report {
    input: Model,
    files: Vec<Picked>,
    error: String,
}

impl Report {
    fn new(cx: &App) -> Self {
        Self { input: Model::new(cx), files: Vec::new(), error: String::new() }
    }

    fn choose(&mut self, chosen: &Chosen) {
        self.files.extend(chosen.files.iter().cloned());
        let refused = chosen.refused.iter().map(|file| format!("{}: {}", file.name, file.words));
        self.error = refused.collect::<Vec<_>>().join("\n");
    }
}

impl Render for Report {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.iter().enumerate().map(|(at, file)| {
            FileItem::new(at.to_string(), file.name.clone()).size(file.size)
        });
        let choose = cx.listener(|report, chosen: &Chosen, _, cx| {
            report.choose(chosen);
            cx.notify();
        });
        FileInput::new("screenshots", "Screenshots")
            .description("PNG or JPEG, up to 5 MB each.")
            .rules(Rules::new().accept("image/png,image/jpeg").multiple().max_size(5_000_000))
            .files(files)
            .error(self.error.clone())
            .on_remove(cx.listener(|report, key: &str, _, cx| {
                if let Ok(at) = key.parse::<usize>() {
                    report.files.remove(at);
                    cx.notify();
                }
            }))
            .build(theme(false), &self.input, choose, window, cx)
    }
}
```

People can drop files, pick them in the system dialog or paste them while the field has focus. While files are over the field it tells whether they fit. `Picked::source` is the path of a file, or the contents of a pasted image.

Show an upload with `FileItem::progress`, and its end with `FileItem::failed` or neither. Add `on_retry` for a button on failed files. Keys here are positions; give each file a key of its own when uploads finish in any order.
