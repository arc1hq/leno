#![cfg(test)]

use gpui::{
    App, ClickEvent, Context, Entity, ExternalPaths, FileDropEvent, Focusable, KeyUpEvent,
    Keystroke, Modifiers, Pixels, Render, SharedString, TestAppContext, VisualTestContext, Window,
    div, prelude::*, px, size,
};
use leno_gpui_ui::{
    ButtonKind, ButtonSize, Composer, Controls, FileItem, TriggerMenu,
    composer::Model,
    file_input::{Chosen, Rules},
    theme,
    token_input::{Token, TokenText},
    trigger_menu::{self, Event, Item, Rule},
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Page {
    composer: Model,
    menu: Entity<trigger_menu::Model>,
    takes_files: bool,
    files: Vec<(&'static str, FileItem)>,
    error: SharedString,
    answering: bool,
    disabled: bool,
    compact: bool,
    enter_adds_line: bool,
    rows: Option<u16>,
    own: usize,
    sent: Vec<String>,
    retried: Vec<String>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let page = cx.weak_entity();
        let stop = move |_: &mut Window, cx: &mut App| {
            page.update(cx, |page, cx| {
                page.answering = false;
                cx.notify();
            })
            .ok();
        };
        let pick = cx.listener(|page, _: &ClickEvent, _, _| page.own += 1);
        let mut composer = Composer::new("message", "Message")
            .placeholder("Write a message")
            .description("Everyone here can read it.")
            .error(self.error.clone())
            .disabled(self.disabled)
            .compact(self.compact)
            .enter_adds_line(self.enter_adds_line)
            .icon(|_| Some(div().size_full().into_any_element()))
            .start(div().debug_selector(|| "own".into()).child("Model"))
            .start(
                Controls::new(t)
                    .button_size(ButtonSize::Xs)
                    .button("pick", "Pick", ButtonKind::Ghost, pick)
                    .debug_selector(|| "pick".into()),
            )
            .answering(self.answering, stop)
            .on_remove(cx.listener(|page, key: &str, _, cx| {
                page.files.retain(|(known, _)| *known != key);
                cx.notify();
            }))
            .on_retry(cx.listener(|page, key: &str, _, _| page.retried.push(key.into())));
        if let Some(rows) = self.rows {
            composer = composer.max_rows(rows);
        }
        if self.takes_files {
            let choose = cx.listener(|page, chosen: &Chosen, _, cx| {
                let files = chosen.files.iter();
                page.files
                    .extend(files.map(|file| ("new", FileItem::new("new", file.name.clone()))));
                if let Some(refused) = chosen.refused.first() {
                    page.error = refused.words.clone();
                }
                cx.notify();
            });
            let rules = Rules::new().accept(".toml").multiple();
            let files = self.files.iter().map(|(_, file)| file.clone());
            composer = composer.files(rules, files, choose);
        }
        let send = cx.processor(|page, message: TokenText, _, cx| {
            page.sent.push(message.encode());
            page.files.clear();
            cx.notify();
            true
        });
        let field = composer.build(t, &self.composer, send, window, cx);
        let items = [
            Item::new("ada", "Ada Lovelace"),
            Item::new("grace", "Grace Hopper"),
        ];
        let menu = TriggerMenu::new("people", "People").build(t, &self.menu, &items, window, cx);
        div()
            .size_full()
            .p(px(20.))
            .child(div().w(px(360.)).child(field))
            .child(menu)
    }
}

struct Ui<'a> {
    page: Entity<Page>,
    cx: &'a mut VisualTestContext,
}

fn open(cx: &mut TestAppContext, change: impl FnOnce(&mut Page)) -> Ui<'_> {
    let (page, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        let composer = Model::new(window, cx);
        let editor = composer.editor().clone();
        let menu = cx.new(|cx| trigger_menu::Model::new(&editor, [Rule::new("@")], window, cx));
        cx.subscribe_in(&menu, window, |_, menu, event: &Event, window, cx| {
            let token = Token::new("person", event.key.as_str(), "Ada Lovelace");
            menu.update(cx, |menu, cx| menu.insert(&event.found, token, window, cx));
        })
        .detach();
        let mut page = Page {
            composer,
            menu,
            takes_files: true,
            files: Vec::new(),
            error: SharedString::default(),
            answering: false,
            disabled: false,
            compact: false,
            enter_adds_line: false,
            rows: None,
            own: 0,
            sent: Vec::new(),
            retried: Vec::new(),
        };
        change(&mut page);
        page
    });
    cx.simulate_resize(size(px(400.), px(500.)));
    cx.run_until_parked();
    Ui { page, cx }
}

fn writing<'a>(cx: &'a mut TestAppContext, text: &str) -> Ui<'a> {
    let mut ui = open(cx, |_| {});
    ui.click("message-text");
    ui.cx.simulate_input(text);
    ui
}

impl Ui<'_> {
    fn edit(&mut self, change: impl FnOnce(&mut Page)) {
        self.page.update(self.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn read<T>(&self, read: impl FnOnce(&Page) -> T) -> T {
        self.page.read_with(self.cx, |page, _| read(page))
    }

    fn text(&self) -> String {
        let text = |page: &Page, cx: &App| page.composer.editor().read(cx).value().encode();
        self.page.read_with(self.cx, text)
    }

    fn writes(&mut self) -> bool {
        let page = self.page.clone();
        self.cx.update(|window, cx| {
            let editor = page.read(cx).composer.editor();
            editor.focus_handle(cx).is_focused(window)
        })
    }

    fn height(&mut self, selector: &'static str) -> f32 {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is missing");
        bounds.unwrap_or_default().size.height / px(1.)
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

fn files() -> Vec<(&'static str, FileItem)> {
    vec![
        ("a", FileItem::new("a", "a.png").size(1_200_000)),
        ("b", FileItem::new("b", "b.png").progress(Some(40.))),
        ("c", FileItem::new("c", "c.png").failed("No connection")),
    ]
}

fn is(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.5
}

#[gpui::test]
fn enter_and_the_button_send(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "one");
    ui.keys("enter");
    ui.cx.simulate_input("two");
    ui.click("message-send");
    ui.cx.simulate_input("three");
    assert_eq!(ui.read(|page| page.sent.clone()), ["one", "two"]);
    assert_eq!(ui.text(), "three");
}

#[gpui::test]
fn the_app_can_let_enter_add_a_line(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "one");
    ui.edit(|page| page.enter_adds_line = true);
    ui.keys("enter");
    ui.cx.simulate_input("two");
    assert!(ui.read(|page| page.sent.is_empty()));
    ui.keys("secondary-enter");
    assert_eq!(ui.read(|page| page.sent.clone()), ["one\ntwo"]);
}

#[gpui::test]
fn the_parts_have_names(cx: &mut TestAppContext) {
    let mut ui = open(cx, |page| page.files = files());
    let tree = ui.heard();
    for name in [
        r#""role":"MultilineTextInput","on_action":["Focus"],"label":"Message""#,
        r#""label":"Removea.png""#,
        r#""label":"Tryc.pngagain""#,
        r#""label":"Attachfiles""#,
        r#""label":"Send""#,
        r#""label":"Uploadingb.png""#,
        "Everyoneherecanreadit.",
    ] {
        assert!(tree.contains(name), "{name} is missing from {tree}");
    }
    ui.edit(|page| {
        page.answering = true;
        page.takes_files = false;
        page.error = "Too long".into();
    });
    let tree = ui.heard();
    assert!(tree.contains(r#""label":"Stop""#) && !tree.contains(r#""label":"Send""#));
    assert!(!tree.contains("Attachfiles"));
    assert!(tree.contains("Invalid:Toolong"), "{tree}");
}

#[gpui::test]
fn the_button_stops_the_answer(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "next");
    ui.edit(|page| page.answering = true);
    ui.keys("enter");
    assert!(ui.read(|page| page.sent.is_empty()));
    ui.click("message-send");
    assert!(ui.read(|page| !page.answering));
    ui.keys("enter");
    assert_eq!(ui.read(|page| page.sent.clone()), ["next"]);
}

#[gpui::test]
fn files_hold_the_message_back_until_they_are_ready(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    ui.edit(|page| page.files = files());
    ui.keys("enter");
    ui.click("message-file-c-retry");
    assert_eq!(ui.read(|page| page.retried.clone()), ["c"]);
    ui.click("message-file-c-remove");
    ui.keys("enter");
    assert!(ui.read(|page| page.sent.is_empty()));
    ui.click("message-file-b-remove");
    ui.click("message-file-a-remove");
    assert!(ui.writes());
    ui.keys("enter");
    assert_eq!(ui.read(|page| page.sent.clone()), ["hi"]);
}

#[gpui::test]
fn dropped_files_show_and_refused_ones_say_why(cx: &mut TestAppContext) {
    let mut ui = open(cx, |_| {});
    let position = ui
        .cx
        .debug_bounds("message-box")
        .unwrap_or_default()
        .center();
    let paths = ["Cargo.toml", "README.md"].map(std::path::PathBuf::from);
    let paths = ExternalPaths(paths.into_iter().collect());
    let entered = FileDropEvent::Entered { position, paths };
    ui.cx.simulate_event(entered);
    ui.cx.simulate_event(FileDropEvent::Submit { position });
    ui.cx.run_until_parked();
    assert!(ui.cx.debug_bounds("message-file-new").is_some());
    assert!(ui.heard().contains("Invalid:"));
    assert!(ui.writes());
}

#[gpui::test]
fn a_mention_takes_enter_before_the_message_does(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "ask @");
    ui.keys("enter");
    assert!(ui.read(|page| page.sent.is_empty()));
    ui.keys("enter");
    let sent = ui.read(|page| page.sent.clone());
    assert_eq!(sent, ["ask [@Ada Lovelace](person:ada) "]);
}

#[gpui::test]
fn the_text_grows_up_to_its_rows(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "a");
    let (text, edge) = (ui.height("message"), ui.height("message-box"));
    ui.keys("shift-enter");
    assert!(is(ui.height("message"), 2. * text));
    assert!(is(ui.height("message-box"), edge + text));
    for _ in 0..12 {
        ui.keys("shift-enter");
    }
    assert!(is(ui.height("message"), 8. * text));
    ui.edit(|page| page.rows = Some(3));
    assert!(is(ui.height("message"), 3. * text));
    ui.keys("enter");
    assert!(is(ui.height("message"), text));
}

#[gpui::test]
fn a_press_beside_the_text_writes(cx: &mut TestAppContext) {
    let mut ui = open(cx, |_| {});
    ui.click("own");
    assert!(ui.writes());
}

#[gpui::test]
fn a_disabled_composer_does_nothing(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    ui.edit(|page| {
        page.files = vec![("a", FileItem::new("a", "a.png"))];
        page.disabled = true;
    });
    assert!(!ui.writes());
    for part in ["message-send", "message-file-a-remove", "message-text"] {
        ui.click(part);
    }
    ui.keys("enter");
    assert!(!ui.writes());
    assert_eq!(ui.read(|page| (page.sent.len(), page.files.len())), (0, 1));
}

#[gpui::test]
fn your_own_controls_stay_yours_in_a_disabled_composer(cx: &mut TestAppContext) {
    let mut ui = open(cx, |page| page.disabled = true);
    ui.click("pick");
    assert_eq!(ui.read(|page| page.own), 1);
    let middle = |ui: &mut Ui, part| {
        let bounds = ui.cx.debug_bounds(part).unwrap_or_default();
        bounds.center().y / px(1.)
    };
    assert!(is(middle(&mut ui, "pick"), middle(&mut ui, "message-send")));
}

#[gpui::test]
fn compact_takes_less_room(cx: &mut TestAppContext) {
    let mut ui = open(cx, |_| {});
    let regular: Pixels = px(ui.height("message-box"));
    ui.edit(|page| page.compact = true);
    assert!(px(ui.height("message-box")) < regular);
}
