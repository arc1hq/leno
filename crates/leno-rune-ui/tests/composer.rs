use leno_rune_ui::{
    ButtonKind, Composer, Controls, FileItem, TriggerMenu,
    composer::Model,
    file_input::Rules,
    icons, theme,
    token_input::{Token, TokenText},
    trigger_menu::{self, Input, Item, Rule, rows},
};
use rune::{Cx, El, Env, FileHandle, Key, KeyEvent, Mods, Runtime, Tx, col, rune_a11y::Role, text};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct App {
    composer: Model,
    menu: trigger_menu::Model,
    takes_files: bool,
    files: Vec<FileItem>,
    error: &'static str,
    answering: bool,
    disabled: bool,
    compact: bool,
    enter_adds_line: bool,
    rows: Option<u16>,
    picks: bool,
    own: usize,
    sent: Vec<String>,
    retried: Vec<String>,
}

fn items() -> Vec<Item<'static>> {
    vec![
        Item::new("ada", "Ada Lovelace"),
        Item::new("grace", "Grace Hopper"),
    ]
}

fn on_menu(s: &mut App, input: Input<String>, tx: &mut Tx) {
    if let Some(choice) = s.menu.on("people", input, &rows(&items()), tx) {
        let token = Token::new("person", choice.key.as_str(), "Ada Lovelace");
        s.menu.insert(s.composer.edit_mut(), &choice.found, token);
    }
}

fn send(s: &mut App, message: &TokenText) -> bool {
    s.sent.push(message.encode());
    s.files.clear();
    true
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = theme(false).with_motion_scale(0.0);
    let items = items();
    let menu = TriggerMenu::new("people", "People");
    let bind = menu.field(
        &s.menu,
        &items,
        |s: &mut App| s.composer.edit_mut(),
        |s| &mut s.menu,
        on_menu,
    );
    let mut composer = Composer::new("Message")
        .placeholder("Write a message")
        .description("Everyone here can read it.")
        .error(s.error)
        .disabled(s.disabled)
        .compact(s.compact)
        .enter_adds_line(s.enter_adds_line)
        .icon(&|_| Some(&icons::CHECK))
        .bind(&bind)
        .start(text("Model").key("own"))
        .answering(s.answering, |s: &mut App, _| s.answering = false)
        .on_remove(|s, key, _| s.files.retain(|file| !is(file, key)))
        .on_retry(|s, key, _| s.retried.push(key.to_owned()));
    if let Some(rows) = s.rows {
        composer = composer.max_rows(rows);
    }
    if s.picks {
        let controls = Controls::new(t);
        let pick = controls.button("pick", "Pick", ButtonKind::Ghost, |s: &mut App, _| {
            s.own += 1;
        });
        composer = composer.start(pick);
    }
    if s.takes_files {
        let rules = Rules::new().accept("image/png").multiple();
        composer = composer.files(rules, s.files.iter().cloned(), |s, chosen, _| {
            let files = chosen.files.iter();
            s.files
                .extend(files.map(|file| FileItem::new(file.name(), file.name())));
            if let Some(refused) = chosen.refused.first() {
                s.error = if refused.name == "b.txt" {
                    "Only PNG"
                } else {
                    ""
                };
            }
        });
    }
    let field = composer.build(
        t,
        &s.composer,
        |s| &mut s.composer,
        |s, text, _| send(s, &text),
    );
    let caret = cx.caret("message");
    let field_at = ("message", caret);
    let list = menu.build(t, &s.menu, &items, field_at, |s| &mut s.menu, on_menu);
    let page = col().w_full().h_full().padding(20.0);
    leno_rune::overlay::root(page.child(field).child(list))
}

/// Whether a file has this key.
fn is(file: &FileItem, key: &str) -> bool {
    format!("{file:?}").contains(&format!("key: {key:?}"))
}

type Rt = Runtime<App>;

fn open(change: impl FnOnce(&mut App)) -> Rt {
    let mut app = App {
        composer: Model::new("message"),
        menu: trigger_menu::Model::new([Rule::new("@")]),
        takes_files: true,
        files: Vec::new(),
        error: "",
        answering: false,
        disabled: false,
        compact: false,
        enter_adds_line: false,
        rows: None,
        picks: false,
        own: 0,
        sent: Vec::new(),
        retried: Vec::new(),
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (400.0, 500.0), Env::default());
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Rt) {
    for _ in 0..3 {
        rt.frame(1.0);
    }
}

fn edit(rt: &mut Rt, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    settle(rt);
}

fn click(rt: &mut Rt, key: &str) {
    rt.click(key);
    settle(rt);
}

fn key(rt: &mut Rt, event: impl Into<KeyEvent>) {
    rt.key(event.into());
    settle(rt);
}

/// Press Return with these keys held.
fn hold(rt: &mut Rt, mods: Mods) {
    let mut event = KeyEvent::from(Key::Enter);
    event.mods = mods;
    key(rt, event);
}

fn write(rt: &mut Rt, words: &str) {
    for letter in words.chars() {
        key(rt, Key::Text(letter.to_string()));
    }
}

fn writing(words: &str) -> Rt {
    let mut rt = open(|_| {});
    click(&mut rt, "message");
    write(&mut rt, words);
    rt
}

fn height(rt: &Rt, key: &str) -> f32 {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0[3]
}

fn names(rt: &Rt, role: Role) -> Vec<String> {
    let nodes = rt.accessibility_tree().nodes.into_iter();
    nodes
        .map(|(_, node)| node)
        .filter(|node| node.role() == role)
        .filter_map(|node| node.label().map(ToOwned::to_owned))
        .collect()
}

fn files() -> Vec<FileItem> {
    vec![
        FileItem::new("a", "a.png").size(1_200_000),
        FileItem::new("b", "b.png").size(900).progress(Some(40.0)),
        FileItem::new("c", "c.png").failed("No connection"),
    ]
}

#[test]
fn return_and_the_button_send() {
    let mut rt = writing("one");
    key(&mut rt, Key::Enter);
    write(&mut rt, "two");
    click(&mut rt, "message-send");
    write(&mut rt, "three");
    assert_eq!(rt.state.sent, ["one", "two"]);
    assert_eq!(rt.state.composer.edit().text, "three");
}

#[test]
fn the_app_can_let_return_add_a_line() {
    let mut rt = writing("one");
    edit(&mut rt, |s| s.enter_adds_line = true);
    key(&mut rt, Key::Enter);
    write(&mut rt, "two");
    assert_eq!(rt.state.sent.len(), 0);
    let command = Mods {
        cmd: true,
        ..Mods::default()
    };
    hold(&mut rt, command);
    assert_eq!(rt.state.sent, ["one\ntwo"]);
}

#[test]
fn the_parts_have_names() {
    let mut rt = open(|s| s.files = files());
    assert!(names(&rt, Role::MultilineTextInput).contains(&"Message".to_owned()));
    assert_eq!(
        names(&rt, Role::Button),
        [
            "Remove a.png",
            "Remove b.png",
            "Try c.png again",
            "Remove c.png",
            "Attach files",
            "Send",
        ]
    );
    assert_eq!(names(&rt, Role::ProgressIndicator), ["Uploading b.png"]);
    let words = format!("{:?}", rt.accessibility_tree());
    assert!(words.contains("Everyone here can read it."));
    edit(&mut rt, |s| {
        s.answering = true;
        s.takes_files = false;
        s.error = "Too long";
    });
    assert_eq!(names(&rt, Role::Button), ["Stop"]);
    let words = format!("{:?}", rt.accessibility_tree());
    assert!(words.contains("Too long") && !words.contains("Everyone here"));
}

#[test]
fn the_button_stops_the_answer() {
    let mut rt = writing("next");
    edit(&mut rt, |s| s.answering = true);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent.len(), 0);
    click(&mut rt, "message-send");
    assert!(!rt.state.answering);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent, ["next"]);
}

#[test]
fn files_hold_the_message_back_until_they_are_ready() {
    let mut rt = writing("hi");
    edit(&mut rt, |s| s.files = files());
    key(&mut rt, Key::Enter);
    click(&mut rt, "message-files-retry-c");
    assert_eq!(rt.state.retried, ["c"]);
    click(&mut rt, "message-files-remove-c");
    assert_eq!(rt.state.files.len(), 2);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent.len(), 0);
    click(&mut rt, "message-files-remove-b");
    click(&mut rt, "message-files-remove-a");
    assert_eq!(rt.presented_focus_key(), Some("message"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent, ["hi"]);
}

#[test]
fn dropped_files_show_and_refused_ones_say_why() {
    let mut rt = open(|_| {});
    let said = |rt: &Rt, words: &str| {
        let shown = rt.elements();
        shown.iter().any(|it| it.text.as_deref() == Some(words))
    };
    let over = Some((180.0, 40.0));
    rt.drag_file_handles(over);
    settle(&mut rt);
    assert!(said(&rt, "Drop to add"));
    let file = |name: &str| FileHandle::from_bytes(name, [0; 8]);
    rt.drop_file_handles(vec![file("a.png"), file("b.txt")], over);
    settle(&mut rt);
    assert!(said(&rt, "a.png") && said(&rt, "Only PNG") && !said(&rt, "Drop to add"));
    assert_eq!(rt.presented_focus_key(), Some("message"));
}

#[test]
fn a_mention_takes_return_before_the_message_does() {
    let mut rt = writing("ask @");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent.len(), 0);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent, ["ask [@Ada Lovelace](person:ada) "]);
}

#[test]
fn the_text_grows_up_to_its_rows() {
    let mut rt = writing("a");
    let line = height(&rt, "message-scroll");
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    let box_height = height(&rt, "message-files");
    hold(&mut rt, shift);
    assert!((height(&rt, "message-scroll") - 2.0 * line).abs() < 0.5);
    assert!((height(&rt, "message-files") - box_height - line).abs() < 0.5);
    for _ in 0..12 {
        hold(&mut rt, shift);
    }
    assert!((height(&rt, "message-scroll") - 8.0 * line).abs() < 0.5);
    edit(&mut rt, |s| s.rows = Some(3));
    assert!((height(&rt, "message-scroll") - 3.0 * line).abs() < 0.5);
    key(&mut rt, Key::Enter);
    assert!((height(&rt, "message-scroll") - line).abs() < 0.5);
}

#[test]
fn a_press_beside_the_text_writes() {
    let mut rt = open(|_| {});
    click(&mut rt, "own");
    assert_eq!(rt.presented_focus_key(), Some("message"));
}

#[test]
fn a_disabled_composer_does_nothing() {
    let mut rt = writing("hi");
    edit(&mut rt, |s| {
        s.files = vec![FileItem::new("a", "a.png")];
        s.disabled = true;
    });
    assert_eq!(rt.presented_focus_key(), None);
    for part in ["message-send", "message-files-remove-a", "message"] {
        click(&mut rt, part);
    }
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent.len(), 0);
    assert_eq!(rt.state.files.len(), 1);
}

#[test]
fn your_own_controls_stay_yours_in_a_disabled_composer() {
    let mut rt = open(|s| (s.picks, s.disabled) = (true, true));
    click(&mut rt, "pick");
    assert_eq!(rt.state.own, 1);
}

#[test]
fn compact_takes_less_room() {
    let mut rt = open(|_| {});
    let regular = height(&rt, "message-files");
    edit(&mut rt, |s| s.compact = true);
    assert!(height(&rt, "message-files") < regular);
}
