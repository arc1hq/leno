use super::*;
use crate::token_input::{Token, editor};
use rune::{
    ClipboardContent, ClipboardImage, Cx, Env, FileHandle, Ime, Key, KeyEvent, Mods, Runtime,
    TextStyle, col, row, text_input,
};

const FIELD: (f32, f32) = (20.0, 120.0);

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct App {
    composer: Composer,
    takes_files: bool,
    files: Vec<(String, Upload)>,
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

fn send(s: &mut App, message: &TokenText) -> bool {
    s.tried += 1;
    if s.refuses {
        return false;
    }
    s.sent.push(message.encode());
    s.files.clear();
    s.answering = s.answers;
    true
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let shown = s.composer.bind(
        Options {
            rules: s.takes_files.then(|| Rules::new().multiple()),
            files: &s.files,
            answering: s.answering,
            disabled: s.disabled,
            enter_adds_line: s.enter_adds_line,
        },
        |s: &mut App| &mut s.composer,
        |s, message, _| send(s, &message),
        |s, chosen, _| {
            let files = chosen.files.iter();
            s.files
                .extend(files.map(|file| (file.name().to_owned(), Upload::Done)));
        },
    );
    let button = |name: &str| row().label(name).size(20.0, 20.0);
    let rows = s.files.iter().map(|(key, _)| {
        let gone = || {
            let key = key.clone();
            move |s: &mut App, _: &mut Tx| s.files.retain(|(file, _)| *file != key)
        };
        let remove = shown.files().remove(button("Remove"), key, gone());
        shown
            .files()
            .item(row().label(key.clone()), key, gone())
            .child(remove)
    });
    let text = text_input(s.composer.edit(), TextStyle::new(14.0, 400.0))
        .label("Message")
        .size(200.0, 40.0);
    let name = if s.answering { "Stop" } else { "Send" };
    let bar = row()
        .child(shown.files().choose(button("Attach")))
        .child(shown.action(button(name), |s: &mut App, _| {
            s.stopped += 1;
            s.answering = false;
        }));
    let field = col()
        .label("Message")
        .size(300.0, 160.0)
        .child(shown.text(text))
        .child(bar)
        .child(shown.files().list(col().label("Files")).children(rows));
    col().w_full().h_full().child(shown.field(field))
}

type Rt = Runtime<App>;

fn open(change: impl FnOnce(&mut App)) -> Rt {
    let mut app = App {
        composer: Composer::new("message"),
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
    change(&mut app);
    let mut rt = Runtime::new(app, view, (400.0, 400.0), Env::default());
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Rt) {
    for _ in 0..3 {
        rt.frame(0.0);
    }
}

fn edit(rt: &mut Rt, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    settle(rt);
}

fn press(rt: &mut Rt, key: Key, mods: Mods) {
    let mut event = KeyEvent::from(key.clone());
    event.mods = mods;
    rt.key(event);
    settle(rt);
    rt.key_up(key.into());
    settle(rt);
}

fn key(rt: &mut Rt, pressed: Key) {
    press(rt, pressed, Mods::default());
}

fn typed(rt: &mut Rt, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

fn click(rt: &mut Rt, target: &str) {
    rt.click(target);
    settle(rt);
}

fn focused(rt: &Rt) -> String {
    rt.presented_focus_key().unwrap_or_default().to_owned()
}

fn writing(text: &str) -> Rt {
    let mut rt = open(|_| {});
    click(&mut rt, "message");
    typed(&mut rt, text);
    rt
}

fn shift() -> Mods {
    Mods {
        shift: true,
        ..Mods::default()
    }
}

fn command() -> Mods {
    let mac = cfg!(target_os = "macos");
    Mods {
        cmd: mac,
        ctrl: !mac,
        ..Mods::default()
    }
}

fn image() -> ClipboardImage {
    ClipboardImage::from_rgba(1, 1, &[0; 4]).unwrap()
}

#[test]
fn nothing_takes_focus_when_it_appears() {
    let rt = open(|_| {});
    assert_eq!(focused(&rt), "");
}

#[test]
fn return_sends_and_the_text_keeps_focus() {
    let mut rt = writing("one");
    press(&mut rt, Key::Enter, shift());
    typed(&mut rt, "two");
    assert_eq!(rt.state.sent.len(), 0);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent, ["one\ntwo"]);
    assert_eq!(rt.state.composer.edit().text, "");
    assert_eq!(focused(&rt), "message");
    typed(&mut rt, "three");
    press(&mut rt, Key::Enter, command());
    assert_eq!(rt.state.sent[1..], ["three"]);
}

#[test]
fn return_can_add_a_line_instead() {
    let mut rt = open(|s| s.enter_adds_line = true);
    click(&mut rt, "message");
    typed(&mut rt, "one");
    key(&mut rt, Key::Enter);
    press(&mut rt, Key::Enter, shift());
    assert_eq!(rt.state.composer.edit().text, "one\n\n");
    assert_eq!(rt.state.tried, 0);
    press(&mut rt, Key::Enter, command());
    assert_eq!(rt.state.tried, 1);
}

#[test]
fn a_refused_message_stays() {
    let mut rt = writing("hi");
    rt.state.refuses = true;
    key(&mut rt, Key::Enter);
    click(&mut rt, "message-send");
    assert_eq!(rt.state.tried, 2);
    assert_eq!(rt.state.composer.edit().text, "hi");
    assert_eq!(focused(&rt), "message");
}

#[test]
fn a_held_return_sends_once() {
    let mut rt = writing("hi");
    rt.state.refuses = true;
    rt.key(Key::Enter.into());
    settle(&mut rt);
    rt.repeat_key(Key::Enter.into());
    settle(&mut rt);
    assert_eq!(rt.state.tried, 1);
}

#[test]
fn return_belongs_to_the_input_method_while_it_composes() {
    let mut rt = writing("a");
    rt.ime(Ime::Preedit("に".into(), None, vec![]));
    settle(&mut rt);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.tried, 0);
    click(&mut rt, "message-send");
    assert_eq!(rt.state.sent, ["aに"], "the button takes what is written");
}

#[test]
fn nothing_is_sent_without_text_or_files() {
    let mut rt = writing("  ");
    key(&mut rt, Key::Enter);
    click(&mut rt, "message-send");
    assert_eq!(rt.state.tried, 0);
    edit(&mut rt, |s| s.files.push(("a.png".into(), Upload::Done)));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.tried, 1);
}

#[test]
fn a_message_waits_for_its_files_and_says_so() {
    let mut rt = writing("hi");
    for upload in [Upload::Running, Upload::Failed] {
        edit(&mut rt, |s| s.files = vec![("a.png".into(), upload)]);
        key(&mut rt, Key::Enter);
        click(&mut rt, "message-send");
        assert_eq!(rt.state.tried, 0);
        let tree = format!("{:?}", rt.accessibility_tree());
        let words = match upload {
            Upload::Failed => "Try the failed file again, or remove it",
            Upload::Running | Upload::Done => "Wait for the files to upload",
        };
        assert!(tree.contains(words), "{tree}");
    }
}

#[test]
fn a_disabled_composer_does_nothing() {
    let mut rt = writing("hi");
    edit(&mut rt, |s| s.disabled = true);
    click(&mut rt, "message");
    key(&mut rt, Key::Enter);
    click(&mut rt, "message-send");
    rt.drop_file_handles(vec![FileHandle::from_bytes("a.png", [0; 8])], Some(FIELD));
    settle(&mut rt);
    assert_eq!(rt.state.tried + rt.state.files.len(), 0);
}

#[test]
fn a_double_click_does_not_stop_the_answer_it_starts() {
    let mut rt = writing("hi");
    rt.state.answers = true;
    click(&mut rt, "message-send");
    click(&mut rt, "message-send");
    assert_eq!((rt.state.sent.len(), rt.state.stopped), (1, 0));
    assert_eq!(focused(&rt), "message");
    typed(&mut rt, "more");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent.len(), 1, "the answer is not there yet");
    assert_eq!(rt.state.composer.edit().text, "more");
}

#[test]
fn the_button_stops_from_the_keyboard() {
    let mut rt = open(|s| s.answering = true);
    click(&mut rt, "message");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "message-send");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.stopped, 1);
    assert_eq!(focused(&rt), "message");
    assert_eq!(rt.state.composer.edit().text, "");
}

#[test]
fn focus_leaves_the_button_when_the_answer_ends() {
    let mut rt = open(|s| s.answering = true);
    click(&mut rt, "message");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    edit(&mut rt, |s| s.answering = false);
    assert_eq!(focused(&rt), "message");
}

#[test]
fn files_come_from_a_paste_and_text_stays_text() {
    let mut rt = writing("a");
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let copied = ClipboardContent::new(path).with_files([path.into()]);
    rt.paste_content(copied);
    settle(&mut rt);
    assert_eq!(rt.state.files[0].0, "Cargo.toml");
    assert_eq!(rt.state.composer.edit().text, "a");
    rt.paste_content(ClipboardContent::default().with_image(image()));
    settle(&mut rt);
    assert_eq!(rt.state.files.len(), 2);
    rt.paste_content(ClipboardContent::new("cell").with_image(image()));
    settle(&mut rt);
    assert_eq!(rt.state.composer.edit().text, "acell");
    assert_eq!(rt.state.files.len(), 2);
}

#[test]
fn a_composer_without_rules_takes_no_files() {
    let mut rt = writing("a");
    edit(&mut rt, |s| s.takes_files = false);
    let copied = ClipboardContent::new("b").with_files(["/tmp/b.png".into()]);
    rt.paste_content(copied);
    rt.drop_file_handles(vec![FileHandle::from_bytes("a.png", [0; 8])], Some(FIELD));
    settle(&mut rt);
    assert_eq!(rt.state.files.len(), 0);
    assert_eq!(rt.state.composer.edit().text, "ab");
}

#[test]
fn a_drop_attaches_and_a_press_opens_no_dialog() {
    let mut rt = open(|_| {});
    rt.drop_file_handles(vec![FileHandle::from_bytes("a.png", [0; 8])], Some(FIELD));
    settle(&mut rt);
    assert_eq!(rt.state.files[0].0, "a.png");
    assert_eq!(focused(&rt), "message");
    rt.pointer_down(FIELD.0, FIELD.1);
    rt.pointer_up(FIELD.0, FIELD.1);
    settle(&mut rt);
    assert!(rt.file_dialog().is_none());
    click(&mut rt, "message-files-choose");
    assert!(rt.file_dialog().is_some());
}

#[test]
fn keys_go_to_the_next_file_and_then_the_text() {
    let file = |name: &str| (name.to_owned(), Upload::Done);
    let mut rt = open(|s| s.files = vec![file("a"), file("b"), file("c")]);
    for _ in 0..6 {
        if focused(&rt) != "message-files-remove-a" {
            key(&mut rt, Key::Tab);
        }
    }
    key(&mut rt, Key::Enter);
    assert_eq!(focused(&rt), "message-files-remove-b");
    key(&mut rt, Key::Delete);
    assert_eq!(focused(&rt), "message-files-remove-c");
    key(&mut rt, Key::Delete);
    assert_eq!(rt.state.files.len(), 0);
    assert_eq!(focused(&rt), "message");
}

#[test]
fn the_pointer_removes_a_file_and_the_text_keeps_focus() {
    let file = |name: &str| (name.to_owned(), Upload::Done);
    let mut rt = writing("hi");
    edit(&mut rt, |s| s.files = vec![file("a"), file("b")]);
    click(&mut rt, "message-files-remove-a");
    assert_eq!(focused(&rt), "message");
    key(&mut rt, Key::Enter);
    assert_eq!(
        rt.state.sent,
        ["hi"],
        "Return does not remove the next file"
    );
}

#[test]
fn tokens_go_with_the_message() {
    let mut rt = writing("ask ");
    edit(&mut rt, |s| {
        let end = s.composer.edit().text.len();
        let ada = TokenText::from(Token::new("person", "1", "Ada"));
        token_input::replace(s.composer.edit_mut(), end..end, ada);
    });
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent, ["ask [@Ada](person:1)"]);
    assert_eq!(editor("").text, rt.state.composer.edit().text);
}
