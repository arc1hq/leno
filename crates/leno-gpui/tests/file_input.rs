use std::path::PathBuf;

use gpui::{
    ClipboardEntry, ClipboardItem, Context, Entity, ExternalPaths, FileDropEvent, FocusHandle,
    Image, ImageFormat, KeyUpEvent, Keystroke, Modifiers, Pixels, Point, Render, SharedString,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui::file_input::{Chosen, FileInput, Fit, Options, Reason, Rules, Source};

const AREA: Point<Pixels> = point(px(100.), px(50.));
const OUTSIDE: Point<Pixels> = point(px(100.), px(300.));

struct Fixture {
    root: FocusHandle,
    input: FileInput,
    rules: Rules,
    files: Vec<SharedString>,
    chosen: Vec<Chosen>,
    disabled: bool,
    /// Takes no new files.
    refuses: bool,
    /// Shows no button that removes a file.
    keeps: bool,
    retried: usize,
}

impl Fixture {
    fn take(&mut self, chosen: &Chosen) {
        self.chosen.push(chosen.clone());
        if self.refuses {
            return;
        }
        if !self.rules.is_multiple() && !chosen.files.is_empty() {
            self.files.clear();
        }
        self.files
            .extend(chosen.files.iter().map(|file| file.name.clone()));
    }
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = Options {
            rules: self.rules.clone(),
            files: &self.files,
            disabled: self.disabled,
            home: None,
        };
        let take = cx.listener(|this, chosen: &Chosen, _, cx| {
            this.take(chosen);
            cx.notify();
        });
        let shown = self.input.clone().bind(options, take, window, cx);
        let rows = self.files.iter().map(|key| {
            let gone = |cx: &Context<Self>| {
                let (key, view) = (key.clone(), cx.weak_entity());
                move |_: &mut Window, cx: &mut gpui::App| {
                    view.update(cx, |this, cx| {
                        this.files.retain(|file| *file != key);
                        cx.notify();
                    })
                    .ok();
                }
            };
            let view = cx.weak_entity();
            let retry = move |_: &mut Window, cx: &mut gpui::App| {
                view.update(cx, |this, _| this.retried += 1).ok();
            };
            let item = div().id(key.clone()).aria_label(key.clone());
            let button =
                |id: &'static str| div().id(id).aria_label(format!("{id} {key}")).size(px(20.));
            shown
                .item(item, key, gone(cx))
                .child(shown.retry(button("Retry"), key, retry))
                .children((!self.keeps).then(|| shown.remove(button("Remove"), key, gone(cx))))
        });
        let choose = div().id("choose").aria_label("Choose files").size(px(20.));
        let area = div().id("area").w(px(200.)).h(px(100.));
        let field = div()
            .id("field")
            .aria_label("Photos")
            .child(shown.area(area).child(shown.choose(choose)))
            .child(
                shown
                    .list(div().id("files").aria_label("Files"))
                    .children(rows),
            );
        div()
            .size_full()
            .track_focus(&self.root)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(shown.field(field))
    }
}

struct App<'a> {
    view: Entity<Fixture>,
    cx: &'a mut VisualTestContext,
    /// Real files, since the binding reads their sizes.
    folder: PathBuf,
}

impl Drop for App<'_> {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, name: &str, rules: Rules) -> Self {
        let folder = format!("leno-file-input-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).ok();
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let root = cx.focus_handle();
            root.focus(window, cx);
            Fixture {
                root,
                input: FileInput::new(cx),
                rules,
                files: Vec::new(),
                chosen: Vec::new(),
                disabled: false,
                refuses: false,
                keeps: false,
                retried: 0,
            }
        });
        cx.simulate_resize(size(px(480.), px(480.)));
        cx.run_until_parked();
        Self { view, cx, folder }
    }

    fn paths(&self, names: &[&str]) -> Vec<PathBuf> {
        let write = |name: &&str| {
            let path = self.folder.join(name);
            assert!(std::fs::write(&path, "twelve bytes").is_ok());
            path
        };
        names.iter().map(write).collect()
    }

    fn hover(&mut self, names: &[&str], position: Point<Pixels>) {
        let paths = ExternalPaths(self.paths(names).into());
        self.cx
            .simulate_event(FileDropEvent::Entered { position, paths });
        self.cx.run_until_parked();
    }

    fn drop_files(&mut self, names: &[&str]) {
        self.hover(names, AREA);
        self.cx
            .simulate_event(FileDropEvent::Submit { position: AREA });
        self.cx.run_until_parked();
    }

    fn answer(&mut self, names: Option<&[&str]>) {
        let paths = names.map(|names| self.paths(names));
        self.cx.simulate_path_prompt_response(|_| paths);
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            if let Ok(keystroke) = Keystroke::parse(key) {
                self.cx.simulate_event(KeyUpEvent { keystroke });
            }
            self.cx.run_until_parked();
        }
    }

    fn edit(&mut self, change: impl FnOnce(&mut Fixture)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn read<T>(&self, read: impl FnOnce(&Fixture) -> T) -> T {
        self.view.read_with(self.cx, |this, _| read(this))
    }

    fn files(&self) -> Vec<String> {
        self.read(|this| this.files.iter().map(ToString::to_string).collect())
    }

    fn dragged(&self) -> Option<Fit> {
        self.read(|this| this.input.dragged())
    }

    fn on_choose(&mut self) -> bool {
        let focus = self.read(|this| this.input.focus_handle());
        self.cx.update(|window, _| focus.is_focused(window))
    }

    /// The accessibility tree without spaces.
    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }

    /// What the focused element is called.
    fn focused(&mut self) -> String {
        let tree = self.heard();
        let tree: serde_json::Value = serde_json::from_str(&tree).unwrap_or_default();
        let focus = tree["gpui_focus"].as_str().unwrap_or_default();
        let label = &tree["nodes"][focus]["aria"]["label"];
        label.as_str().unwrap_or_default().to_owned()
    }
}

fn many() -> Rules {
    Rules::new().accept("image/*").multiple()
}

#[gpui::test]
fn the_button_opens_one_dialog(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "dialog", many());
    app.keys("tab enter");
    assert!(app.cx.did_prompt_for_paths());
    app.answer(Some(&["a.png", "notes.txt"]));
    assert_eq!(app.files(), ["a.png"]);
    assert!(!app.cx.did_prompt_for_paths(), "the area opened no second");
    app.read(|this| {
        let chosen = &this.chosen[0];
        assert_eq!(chosen.files[0].size, 12);
        assert!(matches!(&chosen.files[0].source, Source::Path(path) if path.is_file()));
        assert_eq!(chosen.refused[0].name, "notes.txt");
        assert_eq!(chosen.refused[0].reason, Reason::Type);
        assert_eq!(chosen.refused[0].words, "This file type isn’t accepted");
    });
    assert!(app.on_choose());
}

#[gpui::test]
fn a_closed_dialog_changes_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "closed", Rules::new());
    app.cx.simulate_click(AREA, Modifiers::default());
    app.answer(None);
    assert_eq!(app.read(|this| this.chosen.len()), 0);
}

#[gpui::test]
fn a_drag_tells_whether_the_files_fit(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "drag", many().max_files(2));
    app.hover(&["a.png"], OUTSIDE);
    assert_eq!(app.dragged(), None);
    app.cx
        .simulate_event(FileDropEvent::Pending { position: AREA });
    assert_eq!(app.dragged(), Some(Fit::All));
    app.cx
        .simulate_event(FileDropEvent::Pending { position: OUTSIDE });
    assert_eq!(app.dragged(), None);
    app.cx.simulate_event(FileDropEvent::Exited);

    app.hover(&["a.png", "b.txt"], AREA);
    assert_eq!(app.dragged(), Some(Fit::Some));
    app.cx.simulate_event(FileDropEvent::Exited);
    app.cx.run_until_parked();
    assert_eq!(app.dragged(), None, "the drag left the window");

    app.hover(&["b.txt"], AREA);
    assert_eq!(app.dragged(), Some(Fit::None(Reason::Type)));
    assert_eq!(app.files(), [""; 0]);
}

#[gpui::test]
fn dropped_files_join_until_the_list_is_full(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "drop", many().max_files(3));
    app.drop_files(&["a.png", "b.png"]);
    assert_eq!(app.dragged(), None);
    app.drop_files(&["c.png", "d.png"]);
    assert_eq!(app.files(), ["a.png", "b.png", "c.png"]);
    let reason = app.read(|this| this.chosen[1].refused[0].reason);
    assert_eq!(reason, Reason::TooMany);
}

#[gpui::test]
fn a_single_file_is_replaced_but_not_by_a_refused_one(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "single", Rules::new().accept("image/*"));
    app.drop_files(&["a.png"]);
    app.drop_files(&["b.txt"]);
    assert_eq!(app.files(), ["a.png"]);
    app.drop_files(&["b.png"]);
    assert_eq!(app.files(), ["b.png"]);
}

#[gpui::test]
fn folders_are_refused(cx: &mut TestAppContext) {
    let app = App::new(cx, "folder", Rules::new());
    let folder = app.folder.join("album");
    std::fs::create_dir_all(&folder).ok();
    app.cx.simulate_event(FileDropEvent::Entered {
        position: AREA,
        paths: ExternalPaths([folder].into_iter().collect()),
    });
    assert_eq!(app.dragged(), Some(Fit::None(Reason::Unreadable)));
}

#[gpui::test]
fn copied_files_and_images_can_be_pasted(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "paste", many());
    let paste = if cfg!(target_os = "macos") {
        "cmd-v"
    } else {
        "ctrl-v"
    };
    let image = Image::from_bytes(ImageFormat::Png, vec![0; 40]);
    let paths = ExternalPaths(app.paths(&["a.png"]).into());
    let icon = ClipboardEntry::Image(image.clone());
    app.cx.write_to_clipboard(ClipboardItem {
        entries: vec![icon, ClipboardEntry::ExternalPaths(paths)],
    });
    app.keys(paste);
    assert_eq!(app.files(), [""; 0], "focus is somewhere else");
    app.keys("tab");
    app.keys(paste);
    assert_eq!(app.files(), ["a.png"], "the file without its icon");

    app.cx.write_to_clipboard(ClipboardItem::new_image(&image));
    app.keys(paste);
    assert_eq!(app.files(), ["a.png", "Pasted image.png"]);
    let size = app.read(|this| this.chosen[1].files[0].size);
    assert_eq!(size, 40);

    app.cx
        .write_to_clipboard(ClipboardItem::new_string("text".into()));
    app.keys(paste);
    assert_eq!(app.read(|this| this.chosen.len()), 2);
}

#[gpui::test]
fn focus_moves_to_a_neighbor_when_a_file_goes(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "focus", many());
    app.drop_files(&["a.png", "b.png", "c.png"]);
    app.keys("tab tab tab tab tab");
    assert_eq!(app.focused(), "Removeb.png");
    app.keys("enter");
    assert_eq!(app.files(), ["a.png", "c.png"]);
    assert_eq!(app.focused(), "Removec.png");
    app.keys("delete");
    assert_eq!(app.focused(), "Removea.png");
    app.edit(|this| this.files.clear());
    assert!(app.on_choose(), "no file is left");
}

#[gpui::test]
fn focus_stays_in_the_file_after_a_retry(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "retry", many());
    app.drop_files(&["a.png"]);
    app.keys("tab tab enter");
    assert_eq!(app.read(|this| this.retried), 1);
    assert_eq!(app.focused(), "Removea.png");
}

#[gpui::test]
fn focus_goes_to_the_field_after_a_retry_of_a_file_that_stays(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "retry-keeps", many());
    app.edit(|this| this.keeps = true);
    app.drop_files(&["a.png"]);
    app.keys("tab tab enter");
    assert_eq!(app.read(|this| this.retried), 1);
    assert_eq!(app.focused(), "Choosefiles");
}

#[gpui::test]
fn a_disabled_input_takes_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "disabled", many());
    app.keys("tab enter");
    app.edit(|this| this.disabled = true);
    app.answer(Some(&["a.png"]));
    assert_eq!(app.files(), [""; 0], "the dialog was open before");
    app.drop_files(&["a.png"]);
    app.cx.simulate_click(AREA, Modifiers::default());
    assert!(!app.cx.did_prompt_for_paths());
    assert_eq!(app.read(|this| this.chosen.len()), 0);
}

#[gpui::test]
fn people_hear_what_happened_to_their_files(cx: &mut TestAppContext) {
    let mut app = App::new(cx, "voice", many());
    let status = |words: &str| format!(r#""role":"Status","label":"{words}""#);
    let tree = app.heard();
    assert!(
        tree.contains(r#""role":"Group","label":"Photos""#),
        "{tree}"
    );
    assert!(!tree.contains(r#""role":"Status""#));
    app.drop_files(&["a.png", "b.txt"]);
    let tree = app.heard();
    assert!(tree.contains(&status("a.pngadded")), "{tree}");
    assert!(tree.contains(r#""role":"List","label":"Files""#));
    assert!(tree.contains(r#""role":"ListItem""#));
    app.drop_files(&["c.png", "d.png"]);
    assert!(app.heard().contains(&status("2filesadded")));

    app.edit(|this| this.refuses = true);
    app.drop_files(&["e.png"]);
    let tree = app.heard();
    assert!(!tree.contains("e.pngadded"), "the app did not take it");
}
