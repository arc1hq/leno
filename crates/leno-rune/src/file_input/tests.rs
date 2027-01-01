use super::*;
use rune::{ClipboardImage, Cx, Env, KeyEvent, Runtime, col, row};
use std::path::PathBuf;

const FRAME: f64 = 1.0 / 60.0;
const AREA: (f32, f32) = (100.0, 50.0);
const OUTSIDE: (f32, f32) = (100.0, 300.0);

struct App {
    input: FileInput,
    rules: Rules,
    files: Vec<String>,
    chosen: Vec<Chosen>,
    disabled: bool,
    /// Takes no new files.
    refuses: bool,
    /// Shows no button that removes a file.
    keeps: bool,
    retried: usize,
}

impl App {
    fn take(&mut self, chosen: Chosen) {
        if !self.refuses {
            if !self.rules.is_multiple() && !chosen.files.is_empty() {
                self.files.clear();
            }
            let names = chosen.files.iter().map(|file| file.name().to_owned());
            self.files.extend(names);
        }
        self.chosen.push(chosen);
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let options = Options {
        rules: s.rules.clone(),
        files: &s.files,
        disabled: s.disabled,
        home: None,
    };
    let shown = s
        .input
        .bind(options, |s: &mut App, chosen, _| s.take(chosen));
    let rows = s.files.iter().map(|key| {
        let gone = || {
            let key = key.clone();
            move |s: &mut App, _: &mut Tx| s.files.retain(|file| *file != key)
        };
        let button = |name: &str| row().label(format!("{name} {key}")).size(20.0, 20.0);
        shown
            .item(row().label(key.clone()), key, gone())
            .child(shown.retry(button("Retry"), key, |s: &mut App, _| s.retried += 1))
            .children((!s.keeps).then(|| shown.remove(button("Remove"), key, gone())))
    });
    let choose = shown.choose(row().label("Choose files").size(20.0, 20.0));
    let field = col()
        .label("Photos")
        .child(shown.area(col().size(200.0, 100.0)).child(choose))
        .child(shown.list(col().label("Files")).children(rows));
    col()
        .w_full()
        .h_full()
        .items_start()
        .child(shown.field(field))
}

struct Test {
    rt: Runtime<App>,
    /// Real files, since the binding reads their sizes.
    folder: PathBuf,
}

impl Drop for Test {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}

impl Test {
    fn new(name: &str, rules: Rules) -> Self {
        let folder = format!("leno-rune-file-input-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let app = App {
            input: FileInput::new("photos"),
            rules,
            files: Vec::new(),
            chosen: Vec::new(),
            disabled: false,
            refuses: false,
            keeps: false,
            retried: 0,
        };
        let rt = Runtime::new(app, view, (480.0, 480.0), Env::default());
        let mut test = Self { rt, folder };
        test.settle();
        test
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.rt.frame(FRAME);
        }
    }

    fn paths(&self, names: &[&str]) -> Vec<PathBuf> {
        let write = |name: &&str| {
            let path = self.folder.join(name);
            std::fs::write(&path, "twelve bytes").unwrap();
            path
        };
        names.iter().map(write).collect()
    }

    fn hover(&mut self, names: &[&str], at: (f32, f32)) {
        let paths = self.paths(names);
        self.rt.drag_files(paths, Some(at));
        self.settle();
    }

    fn drop_files(&mut self, names: &[&str]) {
        self.hover(names, AREA);
        let paths = self.paths(names);
        self.rt.drop_files(paths, Some(AREA));
        self.settle();
    }

    fn answer(&mut self, names: Option<&[&str]>) {
        let paths = names.map(|names| self.paths(names));
        self.rt.resolve_file_dialog_files(paths).unwrap();
        self.settle();
    }

    fn press(&mut self, keys: &[Key]) {
        for key in keys {
            self.rt.key(KeyEvent::from(key.clone()));
            self.settle();
        }
    }

    fn paste(&mut self, content: &ClipboardContent) {
        let mods = Mods {
            cmd: true,
            ctrl: !cfg!(target_os = "macos"),
            logo: cfg!(target_os = "macos"),
            ..Mods::default()
        };
        self.rt.key(KeyEvent {
            key: Key::Command('v'),
            mods,
        });
        self.settle();
        for request in self.rt.take_clipboard_read_requests() {
            self.rt.complete_clipboard_read(request.id, content.clone());
        }
        self.settle();
    }

    fn click(&mut self, (x, y): (f32, f32)) {
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.settle();
    }

    fn dragged(&self) -> Option<Fit> {
        self.rt.state.input.dragged()
    }

    fn said(&mut self) -> Vec<String> {
        let said = self.rt.take_announcements();
        said.into_iter().map(|(words, _)| words).collect()
    }
}

fn many() -> Rules {
    Rules::new().accept("image/*").multiple()
}

#[test]
fn the_button_opens_one_dialog() {
    let mut test = Test::new("dialog", many());
    test.press(&[Key::Tab, Key::Enter]);
    let (_, options) = test.rt.file_dialog().unwrap();
    assert!(options.filters[0].1.contains(&".png".to_owned()));
    assert!(test.rt.file_dialog_multiple());
    test.answer(Some(&["a.png", "notes.txt"]));
    assert_eq!(test.rt.state.files, ["a.png"]);
    assert!(test.rt.file_dialog().is_none(), "the area opened no second");
    let chosen = &test.rt.state.chosen[0];
    assert_eq!(chosen.files[0].size(), Some(12));
    assert_eq!(chosen.refused[0].name, "notes.txt");
    assert_eq!(chosen.refused[0].reason, Reason::Type);
    assert_eq!(chosen.refused[0].words, "This file type isn’t accepted");
    assert_eq!(test.rt.presented_focus_key(), Some("photos-choose"));
}

#[test]
fn a_closed_dialog_changes_nothing() {
    let mut test = Test::new("closed", Rules::new());
    test.click(AREA);
    let (_, options) = test.rt.file_dialog().unwrap();
    assert_eq!(options.filters.len(), 0, "every type is taken");
    assert!(!test.rt.file_dialog_multiple());
    test.rt.resolve_file_dialog(None).unwrap();
    test.settle();
    assert_eq!(test.rt.state.chosen.len(), 0);
}

#[test]
fn a_type_the_dialog_does_not_know_turns_its_filter_off() {
    let mut test = Test::new("unknown", Rules::new().accept("image/*,application/x-leno"));
    test.click(AREA);
    let (_, options) = test.rt.file_dialog().unwrap();
    assert_eq!(options.filters.len(), 0);
}

#[test]
fn a_drag_tells_whether_the_files_fit() {
    let mut test = Test::new("drag", many().max_files(2));
    test.hover(&["a.png"], OUTSIDE);
    assert_eq!(test.dragged(), None);
    test.hover(&["a.png"], AREA);
    assert_eq!(test.dragged(), Some(Fit::All));
    test.hover(&["a.png"], OUTSIDE);
    assert_eq!(test.dragged(), None);

    test.hover(&["a.png", "b.txt"], AREA);
    assert_eq!(test.dragged(), Some(Fit::Some));
    test.rt.drag_files(Vec::new(), None);
    test.settle();
    assert_eq!(test.dragged(), None, "the drag left the window");

    test.hover(&["b.txt"], AREA);
    assert_eq!(test.dragged(), Some(Fit::None(Reason::Type)));
    assert_eq!(test.rt.state.files, [""; 0]);
}

#[test]
fn a_browser_tells_the_files_when_they_drop() {
    let mut test = Test::new("browser", many());
    test.rt.drag_file_handles(Some(AREA));
    test.settle();
    assert_eq!(test.dragged(), Some(Fit::All));
    let files = ["a", "b"].map(|name| FileHandle::from_bytes(name, [0; 8]));
    let [photo, note] = files;
    let files = vec![photo.with_mime("image/png"), note.with_mime("text/plain")];
    test.rt.drop_file_handles(files, Some(AREA));
    test.settle();
    assert_eq!(test.rt.state.files, ["a"]);
    assert_eq!(test.dragged(), None);
}

#[test]
fn dropped_files_join_until_the_list_is_full() {
    let mut test = Test::new("drop", many().max_files(3));
    test.drop_files(&["a.png", "b.png"]);
    assert_eq!(test.dragged(), None);
    test.drop_files(&["c.png", "d.png"]);
    assert_eq!(test.rt.state.files, ["a.png", "b.png", "c.png"]);
    let refused = &test.rt.state.chosen[1].refused;
    assert_eq!(refused[0].reason, Reason::TooMany);
}

#[test]
fn a_single_file_is_replaced_but_not_by_a_refused_one() {
    let mut test = Test::new("single", Rules::new().accept("image/*"));
    test.drop_files(&["a.png"]);
    test.drop_files(&["b.txt"]);
    assert_eq!(test.rt.state.files, ["a.png"]);
    test.drop_files(&["b.png"]);
    assert_eq!(test.rt.state.files, ["b.png"]);
}

#[test]
fn folders_are_refused() {
    let mut test = Test::new("folder", Rules::new());
    let folder = test.folder.join("album");
    std::fs::create_dir_all(&folder).unwrap();
    test.rt.drag_files(vec![folder], Some(AREA));
    test.settle();
    assert_eq!(test.dragged(), Some(Fit::None(Reason::Unreadable)));
}

#[test]
fn copied_files_and_images_can_be_pasted() {
    let mut test = Test::new("paste", many());
    let image = ClipboardImage::from_rgba(1, 1, &[0; 4]).unwrap();
    let size = image.png().len();
    let files = ClipboardContent::new("")
        .with_files(test.paths(&["a.png"]))
        .with_image(image.clone());
    test.paste(&files);
    assert_eq!(test.rt.state.files, [""; 0], "focus is somewhere else");
    test.press(&[Key::Tab]);
    test.paste(&files);
    assert_eq!(test.rt.state.files, ["a.png"], "the file without its icon");

    test.paste(&ClipboardContent::new("").with_image(image));
    assert_eq!(test.rt.state.files, ["a.png", "Pasted image.png"]);
    let pasted = &test.rt.state.chosen[1].files[0];
    assert_eq!(pasted.size(), u64::try_from(size).ok());

    test.paste(&ClipboardContent::new("text"));
    assert_eq!(test.rt.state.chosen.len(), 2);
}

#[test]
fn focus_moves_to_a_neighbor_when_a_file_goes() {
    let mut test = Test::new("focus", many());
    test.drop_files(&["a.png", "b.png", "c.png"]);
    test.press(&[Key::Tab, Key::Tab, Key::Tab, Key::Tab, Key::Tab]);
    assert_eq!(test.rt.presented_focus_key(), Some("photos-remove-b.png"));
    test.press(&[Key::Enter]);
    assert_eq!(test.rt.state.files, ["a.png", "c.png"]);
    assert_eq!(test.rt.presented_focus_key(), Some("photos-remove-c.png"));
    test.press(&[Key::Delete]);
    assert_eq!(test.rt.presented_focus_key(), Some("photos-remove-a.png"));
    test.rt.update(|s, _| s.files.clear());
    test.settle();
    assert_eq!(test.rt.presented_focus_key(), Some("photos-choose"));
}

#[test]
fn focus_stays_in_the_file_after_a_retry() {
    let mut test = Test::new("retry", many());
    test.drop_files(&["a.png"]);
    test.press(&[Key::Tab, Key::Tab, Key::Enter]);
    assert_eq!(test.rt.state.retried, 1);
    assert_eq!(test.rt.presented_focus_key(), Some("photos-remove-a.png"));
}

#[test]
fn focus_goes_to_the_field_after_a_retry_of_a_file_that_stays() {
    let mut test = Test::new("retry-keeps", many());
    test.rt.state.keeps = true;
    test.drop_files(&["a.png"]);
    test.press(&[Key::Tab, Key::Tab, Key::Enter]);
    assert_eq!(test.rt.state.retried, 1);
    assert_eq!(test.rt.presented_focus_key(), Some("photos-choose"));
}

#[test]
fn a_disabled_input_takes_nothing() {
    let mut test = Test::new("disabled", many());
    test.press(&[Key::Tab, Key::Enter]);
    test.rt.update(|s, _| s.disabled = true);
    test.settle();
    test.answer(Some(&["a.png"]));
    assert_eq!(test.rt.state.files, [""; 0], "the dialog was open before");
    test.drop_files(&["a.png"]);
    test.click(AREA);
    assert!(test.rt.file_dialog().is_none());
    assert_eq!(test.rt.state.chosen.len(), 0);
}

#[test]
fn people_hear_what_happened_to_their_files() {
    let mut test = Test::new("voice", many());
    assert_eq!(test.said(), [""; 0]);
    test.drop_files(&["a.png", "b.txt"]);
    assert_eq!(test.said(), ["a.png added"]);
    let tree = test.rt.accessibility_tree();
    let labels = |role| {
        let nodes = tree
            .nodes
            .iter()
            .filter(move |(_, node)| node.role() == role);
        nodes
            .filter_map(|(_, node)| node.label())
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(rune::rune_a11y::Role::List), ["Files"]);
    assert_eq!(labels(rune::rune_a11y::Role::ListItem), ["a.png"]);
    assert_eq!(
        labels(rune::rune_a11y::Role::Button),
        ["Choose files", "Retry a.png", "Remove a.png"]
    );
    test.drop_files(&["c.png", "d.png"]);
    assert_eq!(test.said(), ["2 files added"]);

    test.rt.update(|s, _| s.refuses = true);
    test.drop_files(&["e.png"]);
    assert_eq!(test.said(), [""; 0], "the app did not take it");
}
