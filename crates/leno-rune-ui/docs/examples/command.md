A `Palette` opens over the page, starts empty each time and closes when a command runs. Bind a shortcut to `Palette::toggle`.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Command, CommandDialog, command::{Item, Palette}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Editor {
    palette: Palette,
    ran: Vec<String>,
}

fn commands() -> [Item<'static>; 3] {
    [
        Item::new("new", "New file").keys(&["⌘", "N"]).group(0),
        Item::new("find", "Find in files").keywords("search").group(0),
        Item::new("theme", "Change theme").keywords("dark light").group(1),
    ]
}

fn view(editor: &Editor, _: &mut Cx<Editor>) -> El {
    let command = Command::new("commands", "Commands").groups(&["Files", "View"]);
    let dialog = CommandDialog::new(command)
        .build(theme(false), &editor.palette, &commands(),
            |s: &mut Editor| &mut s.palette,
            |s, input, tx| {
                let ran = s.palette.on(input, &commands(), tx);
                s.ran.extend(ran);
            });
    let page = col().w_full().h_full().on_key_preview(|s: &mut Editor, key, tx| {
        let pressed = key.is_command('k');
        if pressed {
            s.palette.toggle(tx);
        }
        pressed
    });
    overlay::root(page.child(dialog))
}

let editor = Editor { palette: Palette::new("commands"), ran: Vec::new() };
let mut app = Runtime::new(editor, view, (640.0, 480.0), Env::default());
app.frame(0.0);
app.update(|s, tx| s.palette.toggle(tx));
app.frame(0.0);
app.frame(0.0);
app.key(Key::Text("dark".into()).into());
app.key(Key::Enter.into());
app.frame(0.0);
assert_eq!(app.state.ran, ["theme"]);
assert!(!app.state.palette.is_open());
```

In a real window, call `toggle` from `App::on_key_capture` so the shortcut works wherever focus is.

### In the page

Keep a `Model` and build `Command` itself to show the list without a dialog. Backspace in an empty field sends `Input::Back`, which changes nothing on its own. Handle it to leave a nested page.

```rust
use leno_rune_ui::{Command, command::{Input, Item, Model}, theme};
use rune::El;

#[derive(Default)]
struct Files {
    search: Model,
    folder: Option<&'static str>,
}

fn items(folder: Option<&'static str>) -> Vec<Item<'static>> {
    match folder {
        None => vec![Item::new("docs", "Docs")],
        Some(_) => vec![Item::new("guide", "Guide"), Item::new("notes", "Notes")],
    }
}

fn list(files: &Files) -> El {
    Command::new("files", "Files")
        .empty("No files found")
        .build(theme(false), &files.search, &items(files.folder),
            |s: &mut Files| &mut s.search,
            |s, input, tx| {
                if input == Input::Back {
                    s.folder = None;
                }
                let ran = s.search.on("files", input, &items(s.folder), tx);
                if ran.as_deref() == Some("docs") {
                    s.folder = Some("docs");
                    s.search.on("files", Input::Reset, &items(s.folder), tx);
                }
            })
}

let _ = list(&Files::default());
```

### Items from a server

Pass an `AsyncOptions` to the model's `poll`, as Combobox shows, and build the items from what it holds. `loading`, `failed` and `results` set the words.
