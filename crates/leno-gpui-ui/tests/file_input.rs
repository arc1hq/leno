use std::path::PathBuf;

use gpui::{
    Context, Entity, ExternalPaths, FileDropEvent, FocusHandle, KeyUpEvent, Keystroke, Modifiers,
    Pixels, Point, Render, SharedString, TestAppContext, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use leno_gpui_ui::{
    FileInput, FileItem,
    file_input::{Chosen, Model, Rules},
    theme,
};

const AREA: Point<Pixels> = point(px(160.), px(60.));

struct Fixture {
    root: FocusHandle,
    input: Model,
    rules: Rules,
    files: Vec<FileItem>,
    error: SharedString,
    disabled: bool,
    compact: bool,
    chosen: Vec<Chosen>,
    removed: Vec<String>,
    retried: Vec<String>,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.listener(|this, chosen: &Chosen, _, _| this.chosen.push(chosen.clone()));
        let field = FileInput::new("photos", "Photos")
            .description("PNG only.")
            .error(self.error.clone())
            .disabled(self.disabled)
            .compact(self.compact)
            .rules(self.rules.clone())
            .files(self.files.iter().cloned())
            .on_remove(cx.listener(|this, key: &str, _, _| this.removed.push(key.into())))
            .on_retry(cx.listener(|this, key: &str, _, _| this.retried.push(key.into())))
            .build(theme(false), &self.input, choose, window, cx);
        div()
            .size_full()
            .track_focus(&self.root)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(div().w(px(320.)).child(field))
    }
}

struct App<'a> {
    view: Entity<Fixture>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let root = cx.focus_handle();
            root.focus(window, cx);
            let mut fixture = Fixture {
                root,
                input: Model::new(cx),
                rules: Rules::new().accept("image/png").multiple(),
                files: Vec::new(),
                error: SharedString::default(),
                disabled: false,
                compact: false,
                chosen: Vec::new(),
                removed: Vec::new(),
                retried: Vec::new(),
            };
            change(&mut fixture);
            fixture
        });
        cx.simulate_resize(size(px(360.), px(480.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn edit(&mut self, change: impl FnOnce(&mut Fixture)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn height(&mut self, selector: &'static str) -> Pixels {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is missing");
        bounds.unwrap_or_default().size.height
    }

    fn click(&mut self, selector: &'static str) {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is missing");
        let at = bounds.unwrap_or_default().center();
        self.cx.simulate_click(at, Modifiers::default());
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

    fn drop_files(&mut self, paths: Vec<PathBuf>) {
        let paths = ExternalPaths(paths.into());
        let position = AREA;
        self.cx
            .simulate_event(FileDropEvent::Entered { position, paths });
        self.cx.simulate_event(FileDropEvent::Submit { position });
        self.cx.run_until_parked();
    }

    fn read<T>(&self, read: impl FnOnce(&Fixture) -> T) -> T {
        self.view.read_with(self.cx, |this, _| read(this))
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
}

fn files() -> Vec<FileItem> {
    vec![
        FileItem::new("a", "a.png").size(1_200_000),
        FileItem::new("b", "b.png").size(900).progress(Some(40.)),
        FileItem::new("c", "c.png").failed("No connection"),
    ]
}

#[gpui::test]
fn the_area_names_the_button_and_tells_the_rules(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let tree = app.heard();
    assert!(
        tree.contains(r#""role":"Group","label":"Photos""#),
        "{tree}"
    );
    assert!(tree.contains(r#""label":"Dropfileshere,orclicktobrowse""#));
    assert!(tree.contains("PNGonly."));
    app.edit(|this| {
        this.rules = Rules::new();
        this.error = "Add a photo".into();
    });
    let tree = app.heard();
    assert!(tree.contains(r#""label":"Dropafilehere,orclicktobrowse""#));
    assert!(tree.contains("Invalid:Addaphoto"), "{tree}");
}

#[gpui::test]
fn the_label_focuses_the_button(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.click("photos-label");
    let focus = app.read(|this| this.input.focus_handle());
    assert!(app.cx.update(|window, _| focus.is_focused(window)));
    app.keys("enter");
    assert!(app.cx.did_prompt_for_paths());
}

#[gpui::test]
fn dropped_files_reach_the_app(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.drop_files(vec!["/missing.png".into()]);
    let name = app.read(|this| this.chosen[0].refused[0].name.clone());
    assert_eq!(name, "missing.png");
}

#[gpui::test]
fn each_file_tells_its_size_and_upload(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| this.files = files());
    let tree = app.heard();
    for words in [
        r#""label":"Files""#,
        r#""role":"ListItem""#,
        r#""label":"a.png","description":"1.2MB""#,
        "900bytes·Uploading",
        r#""role":"ProgressIndicator","label":"Uploadingb.png""#,
        r#""role":"Alert","label":"Noconnection""#,
        r#""label":"Removea.png""#,
        r#""label":"Tryc.pngagain""#,
    ] {
        assert!(tree.contains(words), "{words} {tree}");
    }
    assert!(!tree.contains("Trya.pngagain"));
}

#[gpui::test]
fn the_buttons_of_a_file_send_its_key(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| this.files = files());
    app.click("photos-file-c-retry");
    app.click("photos-file-a-remove");
    assert_eq!(app.read(|this| this.retried.clone()), ["c"]);
    assert_eq!(app.read(|this| this.removed.clone()), ["a"]);
}

#[gpui::test]
fn a_disabled_field_ignores_everything(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| {
        this.files = files();
        this.disabled = true;
    });
    app.drop_files(vec!["/missing.png".into()]);
    app.click("photos-area");
    app.click("photos-file-a-remove");
    app.keys("tab enter");
    assert!(!app.cx.did_prompt_for_paths());
    assert_eq!(app.read(|this| this.chosen.len() + this.removed.len()), 0);
}

#[gpui::test]
fn a_compact_field_is_smaller(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| this.files = files());
    let regular = (app.height("photos-area"), app.height("photos-file-a"));
    app.edit(|this| this.compact = true);
    assert!(app.height("photos-area") < regular.0);
    assert!(app.height("photos-file-a") < regular.1);
}
