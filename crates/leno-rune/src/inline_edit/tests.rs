use super::*;
use crate::input::support::{click, editor, key, runtime};
use rune::{Cx, Ime, Runtime, a11y::Action, col, row, text};

struct State {
    edit: InlineEdit<usize>,
    rows: Vec<(usize, String)>,
    saved: Vec<(usize, String)>,
}

const KEYS: [&str; 3] = ["row-0", "row-1", "row-2"];

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the model passes any item by reference"
)]
fn check(_: &usize, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        Err("Enter a name".into())
    } else {
        Ok(())
    }
}

fn handle(s: &mut State, event: Event<usize>, tx: &mut Tx) {
    if let Some(Save { item, text }) = s.edit.on(event, check, tx) {
        s.saved.push((item, text.clone()));
        if let Some(row) = s.rows.iter_mut().find(|(id, _)| *id == item) {
            row.1 = text;
        }
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let rows = s.rows.iter().map(|(id, name)| {
        if s.edit.is_editing(id) {
            let input = editor(s.edit.edit()).size(200.0, 30.0).label("Name");
            field(input, &s.edit, |s: &mut State| &mut s.edit, handle)
        } else {
            let el = row()
                .size(200.0, 30.0)
                .label("Name")
                .child(text(name.clone()));
            display(el, KEYS[*id], *id, name, handle)
        }
    });
    col()
        .children(rows)
        .child(row().key("after").size(40.0, 30.0).focusable(true))
}

fn app() -> Runtime<State> {
    let names = ["Notes", "Plans", "Links"];
    let state = State {
        edit: InlineEdit::new("field"),
        rows: names.into_iter().map(String::from).enumerate().collect(),
        saved: Vec::new(),
    };
    runtime(state, view)
}

fn focused(rt: &Runtime<State>) -> String {
    let tree = rt.accessibility_tree();
    let focus = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    focus
        .and_then(|(_, node)| node.author_id())
        .unwrap_or_default()
        .to_owned()
}

fn focus(rt: &mut Runtime<State>, at: usize) {
    rt.update(|_, tx| tx.focus(KEYS[at], true));
    rt.frame(0.0);
}

fn type_in(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.into()));
    }
}

fn open(rt: &Runtime<State>) -> (Option<usize>, &str) {
    (rt.state.edit.item().copied(), &rt.state.edit.edit().text)
}

fn saved(rt: &mut Runtime<State>) -> Vec<(usize, String)> {
    let mut saved = Vec::new();
    rt.update(|s, _| saved = std::mem::take(&mut s.saved));
    saved
}

#[test]
fn enter_f2_typing_and_a_double_click_open_the_field() {
    let mut rt = app();
    for start in [Key::Enter, Key::Function(2)] {
        focus(&mut rt, 1);
        key(&mut rt, start);
        assert_eq!(open(&rt), (Some(1), "Plans"));
        assert_eq!(focused(&rt), "field");
        key(&mut rt, Key::Escape);
        assert_eq!((open(&rt).0, focused(&rt)), (None, "row-1".into()));
    }
    type_in(&mut rt, "L");
    assert_eq!(open(&rt), (Some(1), "L"));
    key(&mut rt, Key::Escape);
    type_in(&mut rt, " ");
    assert_eq!(open(&rt).0, None);

    click(&mut rt, "row-0");
    assert_eq!((open(&rt).0, focused(&rt)), (None, "row-0".into()));
    click(&mut rt, "row-0");
    assert_eq!((open(&rt).0, focused(&rt)), (Some(0), "field".into()));
    type_in(&mut rt, "Ideas");
    key(&mut rt, Key::Enter);
    assert_eq!(saved(&mut rt), [(0, "Ideas".into())]);
    assert_eq!(focused(&rt), "row-0");
}

#[test]
fn a_screen_reader_can_open_the_field() {
    let mut rt = app();
    assert!(rt.accessibility_action("row-2", Action::Click, None));
    rt.frame(0.0);
    assert_eq!((open(&rt).0, focused(&rt)), (Some(2), "field".into()));
}

#[test]
fn typing_replaces_the_text_and_undo_brings_it_back() {
    let mut rt = app();
    focus(&mut rt, 0);
    type_in(&mut rt, "x");
    assert_eq!(open(&rt), (Some(0), "x"));
    let mut undo = KeyEvent::from(Key::Command('z'));
    undo.mods.cmd = true;
    rt.key(undo);
    rt.frame(0.0);
    assert_eq!(open(&rt), (Some(0), "Notes"));
    key(&mut rt, Key::Enter);
    assert_eq!(saved(&mut rt), [], "nothing changed in the end");
}

#[test]
fn leaving_saves_and_escape_does_not() {
    let mut rt = app();
    focus(&mut rt, 0);
    type_in(&mut rt, "x");
    key(&mut rt, Key::Tab);
    assert_eq!(saved(&mut rt), [(0, "x".into())]);
    assert_eq!(focused(&rt), "row-1", "Tab goes on from the text");

    type_in(&mut rt, "z");
    click(&mut rt, "after");
    assert_eq!(saved(&mut rt), [(1, "z".into())]);
    assert_eq!((open(&rt).0, focused(&rt)), (None, "after".into()));

    focus(&mut rt, 2);
    type_in(&mut rt, "w");
    key(&mut rt, Key::Escape);
    assert_eq!((saved(&mut rt), focused(&rt)), (vec![], "row-2".into()));
}

#[test]
fn a_refused_text_stays_open_with_its_error() {
    let mut rt = app();
    focus(&mut rt, 0);
    for leave in [Key::Enter, Key::Tab] {
        key(&mut rt, Key::Enter);
        key(&mut rt, Key::Backspace);
        key(&mut rt, leave);
        assert_eq!((open(&rt).0, focused(&rt)), (Some(0), "field".into()));
        assert_eq!(rt.state.edit.error(), Some("Enter a name"));
        type_in(&mut rt, "a");
        assert_eq!(rt.state.edit.error(), None, "typing clears it");
        key(&mut rt, Key::Escape);
    }
    key(&mut rt, Key::Enter);
    key(&mut rt, Key::Backspace);
    click(&mut rt, "after");
    assert_eq!((open(&rt).0, focused(&rt)), (Some(0), "after".into()));
    click(&mut rt, "row-1");
    click(&mut rt, "row-1");
    assert_eq!(open(&rt).0, Some(0), "the refused edit comes first");
    assert_eq!((focused(&rt), saved(&mut rt)), ("field".into(), vec![]));
}

#[test]
fn starting_another_item_saves_the_first() {
    let mut rt = app();
    focus(&mut rt, 0);
    type_in(&mut rt, "x");
    rt.update(|s, tx| {
        let event = Event::Start {
            item: 2,
            value: "Links".into(),
            start: Start::SelectAll,
            key: "row-2".into(),
        };
        handle(s, event, tx);
    });
    rt.frame(0.0);
    assert_eq!(saved(&mut rt), [(0, "x".into())]);
    assert_eq!(open(&rt), (Some(2), "Links"));
    assert_eq!(focused(&rt), "field");
    key(&mut rt, Key::Escape);
    assert_eq!(focused(&rt), "row-2");
}

#[test]
fn a_removed_item_ends_without_a_save_and_an_unmounted_one_waits() {
    let mut rt = app();
    focus(&mut rt, 1);
    type_in(&mut rt, "x");
    let mut removed = None;
    rt.update(|s, _| removed = Some(s.rows.remove(1)));
    rt.frame(0.0);
    assert_eq!(open(&rt), (Some(1), "x"));
    assert_eq!(saved(&mut rt), []);
    rt.update(|s, tx| {
        s.rows.extend(removed);
        handle(s, Event::Cancel, tx);
    });
    rt.frame(0.0);
    assert_eq!((open(&rt).0, saved(&mut rt)), (None, vec![]));
}

#[test]
fn a_failed_save_opens_again_and_does_not_steal_focus() {
    let mut rt = app();
    let reopen = |rt: &mut Runtime<State>| {
        rt.update(|s, tx| {
            assert!(
                s.edit
                    .reopen(0, "Notes", "x", "You are offline", "row-0", tx)
            );
        });
        rt.frame(0.0);
    };
    focus(&mut rt, 0);
    type_in(&mut rt, "x");
    key(&mut rt, Key::Enter);
    saved(&mut rt);
    reopen(&mut rt);
    assert_eq!(open(&rt), (Some(0), "x"));
    assert_eq!(focused(&rt), "field");
    assert_eq!(rt.state.edit.error(), Some("You are offline"));
    key(&mut rt, Key::Enter);
    assert_eq!(
        saved(&mut rt),
        [(0, "x".into())],
        "the same text can be tried again"
    );
    assert_eq!(focused(&rt), "row-0");

    click(&mut rt, "after");
    reopen(&mut rt);
    assert_eq!((open(&rt).0, focused(&rt)), (Some(0), "after".into()));
}

#[test]
fn composing_keeps_its_keys_and_another_window_keeps_the_draft() {
    let mut rt = app();
    focus(&mut rt, 0);
    key(&mut rt, Key::Enter);
    rt.ime(Ime::Preedit("ni".into(), None, vec![]));
    rt.frame(0.0);
    key(&mut rt, Key::Enter);
    assert_eq!(open(&rt).0, Some(0), "Enter belongs to the input method");
    rt.ime(Ime::Commit("你".into()));
    rt.frame(0.0);
    rt.window_focus(false);
    rt.frame(0.0);
    assert_eq!(open(&rt), (Some(0), "你"));
    assert_eq!(saved(&mut rt), []);
}
