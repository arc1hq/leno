The app holds the files and uploads them. The field checks each new file against its rules, and passes on the ones that fit and the reason for the others.

```rust
use leno_rune_ui::{FileInput, FileItem, file_input::{Chosen, Model, Rules}, theme};
use rune::{Cx, El, Env, FileHandle, Runtime};

struct Report {
    input: Model,
    files: Vec<FileHandle>,
    error: String,
}

fn choose(report: &mut Report, chosen: Chosen) {
    report.files.extend(chosen.files);
    let refused = chosen.refused.iter().map(|file| format!("{}: {}", file.name, file.words));
    report.error = refused.collect::<Vec<_>>().join("\n");
}

fn view(report: &Report, _: &mut Cx<Report>) -> El {
    let files = report.files.iter().enumerate().map(|(at, file)| {
        FileItem::new(at.to_string(), file.name()).size(file.size().unwrap_or_default())
    });
    FileInput::new("Screenshots")
        .description("PNG or JPEG, up to 5 MB each.")
        .rules(Rules::new().accept("image/png,image/jpeg").multiple().max_size(5_000_000))
        .files(files)
        .error(report.error.as_str())
        .on_remove(|s: &mut Report, key, _| {
            if let Ok(at) = key.parse::<usize>() {
                s.files.remove(at);
            }
        })
        .build(theme(false), &report.input, |s, chosen, _| choose(s, chosen))
}

let report = Report { input: Model::new("screenshots"), files: Vec::new(), error: String::new() };
let mut app = Runtime::new(report, view, (360.0, 400.0), Env::default());
app.frame(0.0);
let image = FileHandle::from_bytes("home.png", [0; 2_000]);
let notes = FileHandle::from_bytes("notes.txt", [0; 40]);
app.drop_file_handles(vec![image, notes], Some((180.0, 80.0)));
app.frame(0.0);
assert_eq!(app.state.files[0].name(), "home.png");
assert_eq!(app.state.error, "notes.txt: This file type isn’t accepted");
```

People can drop files, pick them in the system dialog or paste them while the field has focus. While files are over the field it tells whether they fit.

Show an upload with `FileItem::progress`, and its end with `FileItem::failed` or neither. Add `on_retry` for a button on failed files. Keys here are positions; give each file a key of its own when uploads finish in any order.
