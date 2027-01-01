//! A composer drawn without the kits.

use gpui::{
    App, ClipboardEntry, ClipboardItem, Context, Entity, EntityInputHandler, ExternalPaths,
    FileDropEvent, Focusable, Image, ImageFormat, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Render, SharedString, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui::{
    composer::{Composer, Options, Upload},
    file_input::{Chosen, Rules},
    input::{Input, Token, TokenText},
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Page {
    composer: Composer,
    takes_files: bool,
    files: Vec<(SharedString, Upload)>,
    sent: Vec<String>,
    tried: usize,
    stopped: usize,
    /// The app accepts no message.
    refuses: bool,
    /// Starts to answer with each message.
    answers: bool,
    answering: bool,
    disabled: bool,
    enter_adds_line: bool,
}

impl Page {
    fn send(&mut self, message: &TokenText) -> bool {
        self.tried += 1;
        if self.refuses {
            return false;
        }
        self.sent.push(message.encode());
        self.files.clear();
        self.answering = self.answers;
        true
    }

    fn remove(key: &SharedString, cx: &Context<Self>) -> impl Fn(&mut Window, &mut App) + use<> {
        let (key, page) = (key.clone(), cx.weak_entity());
        move |_, cx| {
            page.update(cx, |page, cx| {
                page.files.retain(|(file, _)| *file != key);
                cx.notify();
            })
            .ok();
        }
    }
}

fn button(name: &str) -> gpui::Stateful<gpui::Div> {
    let name = SharedString::from(name.to_owned());
    div()
        .debug_selector(|| name.to_string())
        .id(name.clone())
        .aria_label(name)
        .size(px(20.))
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let composer = self.composer.clone();
        let shown = composer.bind(
            Options {
                rules: self.takes_files.then(|| Rules::new().multiple()),
                files: &self.files,
                answering: self.answering,
                disabled: self.disabled,
                enter_adds_line: self.enter_adds_line,
            },
            cx.processor(|page, message: TokenText, _, cx| {
                cx.notify();
                page.send(&message)
            }),
            cx.listener(|page, chosen: &Chosen, _, cx| {
                let files = chosen.files.iter();
                page.files
                    .extend(files.map(|file| (file.name.clone(), Upload::Done)));
                cx.notify();
            }),
            window,
            cx,
        );
        let files = self.files.iter();
        let rows = files.map(|(key, _)| {
            let item = div().id(key.clone()).aria_label(key.clone());
            let remove = button(&format!("Remove {key}"));
            shown
                .files()
                .item(item, key, Self::remove(key, cx))
                .child(shown.files().remove(remove, key, Self::remove(key, cx)))
        });
        let rows: Vec<_> = rows.collect();
        let text = shown
            .input(Input::new("message", "Message").grows(true))
            .build(composer.editor(), window, cx)
            .w_full()
            .min_h(px(20.))
            .max_h(px(60.));
        let page = cx.weak_entity();
        let stop = move |_: &mut Window, cx: &mut App| {
            page.update(cx, |page, cx| {
                page.stopped += 1;
                page.answering = false;
                cx.notify();
            })
            .ok();
        };
        let name = if self.answering { "Stop" } else { "Send" };
        let field = div()
            .id("composer")
            .aria_label("Message")
            .w(px(300.))
            .p(px(10.))
            .child(shown.text(div().id("text")).child(text))
            .child(shown.files().choose(button("Attach")))
            .child(shown.action(button(name).debug_selector(|| "action".into()), stop, cx))
            .child(shown.files().list(div().id("files")).children(rows));
        div()
            .size_full()
            .line_height(px(20.))
            .text_size(px(14.))
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                    cx.stop_propagation();
                }
            })
            .child(shown.field(field))
    }
}

struct Ui<'a> {
    page: Entity<Page>,
    cx: &'a mut VisualTestContext,
}

fn open(cx: &mut TestAppContext, change: impl FnOnce(&mut Page)) -> Ui<'_> {
    let (page, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        let mut page = Page {
            composer: Composer::new(window, cx),
            takes_files: true,
            files: Vec::new(),
            sent: Vec::new(),
            tried: 0,
            stopped: 0,
            refuses: false,
            answers: false,
            answering: false,
            disabled: false,
            enter_adds_line: false,
        };
        change(&mut page);
        page
    });
    cx.simulate_resize(size(px(400.), px(400.)));
    cx.run_until_parked();
    Ui { page, cx }
}

fn writing<'a>(cx: &'a mut TestAppContext, text: &str) -> Ui<'a> {
    let mut ui = open(cx, |_| {});
    ui.click("message");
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

    fn clicks(&mut self, selector: &'static str, count: usize) {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is missing");
        let position = bounds.unwrap_or_default().center();
        for click_count in 1..=count {
            self.cx.simulate_event(MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..MouseDownEvent::default()
            });
            self.cx.simulate_event(MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count,
                modifiers: Modifiers::default(),
            });
            self.cx.run_until_parked();
        }
    }

    fn click(&mut self, selector: &'static str) {
        self.clicks(selector, 1);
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

    fn paste(&mut self, entries: Vec<ClipboardEntry>) {
        self.cx.write_to_clipboard(ClipboardItem { entries });
        self.keys("secondary-v");
    }

    fn drop_file(&mut self) {
        let paths = ExternalPaths(
            [std::path::PathBuf::from("Cargo.toml")]
                .into_iter()
                .collect(),
        );
        let position = self.cx.debug_bounds("message").unwrap_or_default().center();
        self.cx
            .simulate_event(FileDropEvent::Entered { position, paths });
        self.cx.simulate_event(FileDropEvent::Submit { position });
        self.cx.run_until_parked();
    }

    fn writes(&mut self) -> bool {
        let focus = self
            .page
            .read_with(self.cx, |page, cx| page.composer.editor().focus_handle(cx));
        self.cx.update(|window, _| focus.is_focused(window))
    }

    fn height(&mut self) -> Pixels {
        let bounds = self.cx.debug_bounds("message");
        bounds.unwrap_or_default().size.height
    }

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
    }
}

#[gpui::test]
fn enter_sends_and_the_text_keeps_focus(cx: &mut TestAppContext) {
    let mut ui = open(cx, |_| {});
    assert!(!ui.writes(), "nothing takes focus when it appears");
    ui.click("message");
    ui.cx.simulate_input("one");
    ui.keys("shift-enter");
    ui.cx.simulate_input("two");
    assert_eq!(ui.read(|page| page.tried), 0);
    ui.keys("enter");
    assert_eq!(ui.read(|page| page.sent.clone()), ["one\ntwo"]);
    assert_eq!(ui.text(), "");
    assert!(ui.writes());
    ui.cx.simulate_input("three");
    ui.keys("secondary-enter");
    assert_eq!(ui.read(|page| page.sent[1].clone()), "three");
}

#[gpui::test]
fn enter_can_add_a_line_instead(cx: &mut TestAppContext) {
    let mut ui = open(cx, |page| page.enter_adds_line = true);
    ui.click("message");
    ui.cx.simulate_input("one");
    ui.keys("enter shift-enter");
    assert_eq!(ui.text(), "one\n\n");
    assert_eq!(ui.read(|page| page.tried), 0);
    ui.keys("secondary-enter");
    assert_eq!(ui.read(|page| page.tried), 1);
}

#[gpui::test]
fn a_refused_message_stays(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    ui.edit(|page| page.refuses = true);
    ui.keys("enter");
    ui.click("action");
    assert_eq!(ui.read(|page| page.tried), 2);
    assert_eq!(ui.text(), "hi");
    assert!(ui.writes());
}

#[gpui::test]
fn a_held_enter_sends_once(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    ui.edit(|page| page.refuses = true);
    for is_held in [false, true, true] {
        ui.cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse("enter").unwrap_or_default(),
            is_held,
            prefer_character_input: false,
        });
    }
    assert_eq!(ui.read(|page| page.tried), 1);
    assert_eq!(ui.text(), "hi");
}

#[gpui::test]
fn enter_belongs_to_the_input_method_while_it_composes(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "a");
    let editor = ui.read(|page| page.composer.editor().clone());
    editor.update_in(ui.cx, |editor, window, cx| {
        editor.replace_and_mark_text_in_range(None, "に", None, window, cx);
    });
    ui.cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap_or_default(),
        is_held: false,
        prefer_character_input: false,
    });
    assert_eq!(ui.read(|page| page.tried), 0);
    ui.click("action");
    assert_eq!(ui.read(|page| page.sent.clone()), ["aに"]);
}

#[gpui::test]
fn nothing_is_sent_without_text_or_files(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "  ");
    ui.keys("enter");
    ui.click("action");
    assert_eq!(ui.read(|page| page.tried), 0);
    ui.edit(|page| page.files.push(("a.png".into(), Upload::Done)));
    ui.keys("enter");
    assert_eq!(ui.read(|page| page.tried), 1);
}

#[gpui::test]
fn a_message_waits_for_its_files_and_says_so(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    for (upload, words) in [
        (Upload::Running, "Wait for the files to upload"),
        (Upload::Failed, "Try the failed file again, or remove it"),
    ] {
        ui.edit(|page| page.files = vec![("a.png".into(), upload)]);
        ui.keys("enter");
        ui.click("action");
        assert_eq!(ui.read(|page| page.tried), 0);
        let tree = ui.tree();
        // The button tells it, and a status speaks it.
        assert!(tree.contains(&format!("Disabled. {words}")), "{tree}");
        assert!(tree.contains(&format!("\"{words}\"")), "{tree}");
    }
}

#[gpui::test]
fn a_disabled_composer_does_nothing(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    ui.edit(|page| page.disabled = true);
    assert!(!ui.writes());
    ui.click("action");
    ui.keys("enter");
    ui.drop_file();
    assert_eq!(ui.read(|page| page.tried + page.files.len()), 0);
}

#[gpui::test]
fn a_double_click_does_not_stop_the_answer_it_starts(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "hi");
    ui.edit(|page| page.answers = true);
    ui.clicks("action", 2);
    assert_eq!(ui.read(|page| (page.sent.len(), page.stopped)), (1, 0));
    assert!(ui.writes());
    ui.cx.simulate_input("more");
    ui.keys("enter");
    assert_eq!(
        ui.read(|page| page.sent.len()),
        1,
        "the answer is not there yet"
    );
    assert_eq!(ui.text(), "more");
    ui.click("action");
    assert_eq!(ui.read(|page| page.stopped), 1);
}

#[gpui::test]
fn focus_leaves_the_button_when_it_stops_or_the_answer_ends(cx: &mut TestAppContext) {
    let mut ui = open(cx, |page| page.answering = true);
    ui.click("message");
    ui.keys("tab tab enter");
    assert_eq!(ui.read(|page| page.stopped), 1);
    assert!(ui.writes());
    ui.edit(|page| page.answering = true);
    ui.keys("tab tab");
    assert!(!ui.writes());
    ui.edit(|page| page.answering = false);
    assert!(ui.writes());
    assert_eq!(ui.text(), "");
}

#[gpui::test]
fn files_come_from_a_paste_and_text_stays_text(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "a");
    let text = |text: &str| ClipboardItem::new_string(text.into()).into_entries().next();
    let image = || ClipboardEntry::Image(Image::from_bytes(ImageFormat::Png, vec![0; 8]));
    let path = std::path::PathBuf::from("Cargo.toml");
    let paths = ExternalPaths([path].into_iter().collect());
    let mut copied = vec![ClipboardEntry::ExternalPaths(paths)];
    copied.extend(text("Cargo.toml"));
    ui.paste(copied);
    assert_eq!(ui.read(|page| page.files[0].0.clone()), "Cargo.toml");
    assert_eq!(ui.text(), "a");
    ui.paste(vec![image()]);
    assert_eq!(ui.read(|page| page.files.len()), 2);
    ui.paste(text("cell").into_iter().chain([image()]).collect());
    assert_eq!(ui.text(), "acell");
    assert_eq!(ui.read(|page| page.files.len()), 2);
}

#[gpui::test]
fn a_composer_without_rules_takes_no_files(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "a");
    ui.edit(|page| page.takes_files = false);
    ui.paste(vec![ClipboardEntry::Image(Image::from_bytes(
        ImageFormat::Png,
        vec![0; 8],
    ))]);
    ui.drop_file();
    assert!(ui.read(|page| page.files.is_empty()));
    assert_eq!(ui.text(), "a");
}

#[gpui::test]
fn a_drop_attaches_and_a_click_opens_no_dialog(cx: &mut TestAppContext) {
    let mut ui = open(cx, |_| {});
    ui.drop_file();
    assert_eq!(ui.read(|page| page.files[0].0.clone()), "Cargo.toml");
    assert!(ui.writes());
    ui.click("message");
    assert!(!ui.cx.did_prompt_for_paths());
    ui.click("Attach");
    assert!(ui.cx.did_prompt_for_paths());
}

#[gpui::test]
fn keys_go_to_the_next_file_and_then_the_text(cx: &mut TestAppContext) {
    let file = |name: &'static str| (name.into(), Upload::Done);
    let mut ui = open(cx, |page| page.files = vec![file("a"), file("b")]);
    ui.click("message");
    // Past the button that attaches and the one that sends.
    ui.keys("tab tab tab enter");
    assert_eq!(ui.read(|page| page.files.len()), 1);
    assert!(!ui.writes());
    ui.keys("delete");
    assert!(ui.read(|page| page.files.is_empty()));
    assert!(ui.writes());
}

#[gpui::test]
fn the_pointer_removes_a_file_and_the_text_keeps_focus(cx: &mut TestAppContext) {
    let file = |name: &'static str| (name.into(), Upload::Done);
    let mut ui = writing(cx, "hi");
    ui.edit(|page| page.files = vec![file("a"), file("b")]);
    ui.click("Remove a");
    assert!(ui.writes());
    ui.keys("enter");
    let sent = ui.read(|page| page.sent.clone());
    assert_eq!(sent, ["hi"], "Enter does not remove the next file");
}

#[gpui::test]
fn tokens_go_with_the_message(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "ask ");
    let editor = ui.read(|page| page.composer.editor().clone());
    editor.update_in(ui.cx, |editor, window, cx| {
        editor.replace(4..4, Token::new("person", "1", "Ada"), window, cx);
    });
    ui.keys("enter");
    assert_eq!(ui.read(|page| page.sent.clone()), ["ask [@Ada](person:1)"]);
}

#[gpui::test]
fn the_text_grows_and_then_scrolls(cx: &mut TestAppContext) {
    let mut ui = writing(cx, "one");
    assert_eq!(ui.height(), px(20.));
    ui.keys("shift-enter");
    assert_eq!(ui.height(), px(40.));
    ui.keys("shift-enter shift-enter shift-enter");
    assert_eq!(ui.height(), px(60.));
    let editor = ui.read(|page| page.composer.editor().clone());
    let seen = |ui: &Ui<'_>, at: usize| {
        editor.read_with(ui.cx, |editor, _| editor.bounds_at(at).is_some())
    };
    assert!(!seen(&ui, 0) && seen(&ui, 7), "the caret stays in view");
    ui.keys("enter");
    assert_eq!(ui.height(), px(20.));
    ui.cx.simulate_input(&"wrap ".repeat(20));
    assert!(ui.height() > px(20.), "a long line wraps");
}
