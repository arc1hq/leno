use super::trigger::{Boundary, Rule};
use super::*;
use crate::input;
use crate::listbox::tests::{assert_active, click, key, runtime};
use crate::token_input::{Token, editor, value};
use rune::{Cx, Key, Mods, Runtime, col, el, text_input};

const STYLE: TextStyle = TextStyle::new(14.0, 400.0);

fn people(count: usize) -> Vec<Row<'static, String>> {
    ["Ada", "Alan", "Barbara", "Grace"]
        .into_iter()
        .take(count)
        .map(|label| Row::Item(Item::new(label.to_lowercase(), label).enabled(label != "Barbara")))
        .collect()
}

struct State {
    edit: TextEdit,
    menu: Model,
    count: usize,
    token: bool,
    refuse: bool,
    submits: usize,
    escapes: usize,
}

fn rows(s: &State) -> Vec<Row<'static, String>> {
    match s.menu.active().map(|found| found.rule) {
        Some(0) => people(s.count),
        Some(_) => vec![Row::Item(Item::new("clear".to_owned(), "Clear"))],
        None => Vec::new(),
    }
}

fn send(s: &mut State, input: Input<String>, tx: &mut Tx) {
    let rows = rows(s);
    let Some(choice) = s.menu.on("people", input, &rows, tx) else {
        return;
    };
    if s.refuse {
        return;
    }
    let State { edit, menu, .. } = s;
    if s.token {
        let token = Token::new("person", choice.key.as_str(), "Ada Lovelace");
        menu.insert(edit, &choice.found, token);
    } else {
        menu.insert(edit, &choice.found, format!("@{}", choice.key).as_str());
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let rows = rows(s);
    let shown = s.menu.shown(&rows);
    let lit = s.menu.highlight_in(&shown);
    let drawn = s.menu.is_open();
    let element = text_input(&s.edit, STYLE).key("edit").size(160.0, 60.0);
    let element = input::textarea(
        element,
        |s: &mut State| &mut s.edit,
        |s, event, _: &mut Tx| {
            s.submits += usize::from(event == input::Event::Submit);
        },
    );
    let element = field(
        element,
        "people",
        lit.as_ref(),
        drawn,
        |s: &mut State| &mut s.edit,
        |s: &mut State| &mut s.menu,
        send,
    );
    let root = crate::overlay::root(col().w_full().h_full().padding(20.0))
        .on_escape(|s: &mut State, _| s.escapes += 1)
        .child(element)
        .child(el().key("away").size(30.0, 30.0).focusable(true));
    let Some(caret) = cx.caret("edit").filter(|_| drawn) else {
        return root;
    };
    let mut options = col().w(120.0);
    for row in shown.rows() {
        if let Row::Item(entry) = row {
            let line = el().size(110.0, 20.0);
            let lit = lit.as_ref() == Some(&entry.key);
            options = options.child(item(
                line,
                "people",
                entry,
                lit,
                |s: &mut State| &mut s.menu,
                send,
            ));
        }
    }
    let at = anchor(caret, "edit", &s.menu, STYLE);
    root.child(popup(list(options, "people"), "people", "edit", at, 4.0))
}

fn app(text: &str) -> Runtime<State> {
    let state = State {
        edit: editor(text),
        menu: Model::new([Rule::new("@"), Rule::new("/").boundary(Boundary::Start)]),
        count: 4,
        token: false,
        refuse: false,
        submits: 0,
        escapes: 0,
    };
    let mut rt = runtime(state, view);
    rt.update(|_, tx| tx.focus("edit", false));
    rt.frame(0.0);
    rt
}

fn typed(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
    rt.frame(0.0);
}

fn chord(rt: &mut Runtime<State>, text: &str, mods: Mods) {
    let mut event = KeyEvent::from(Key::Text(text.into()));
    event.mods = mods;
    rt.key(event);
    rt.frame(0.0);
}

fn lit(rt: &Runtime<State>) -> Option<String> {
    let rows = rows(&rt.state);
    rt.state.menu.highlight_in(&rt.state.menu.shown(&rows))
}

fn is_open(rt: &Runtime<State>) -> bool {
    rt.state.menu.is_open()
}

fn place(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.presented(key).unwrap().0
}

#[test]
fn typing_opens_the_list_at_the_trigger_and_return_inserts() {
    let mut rt = app("");
    typed(&mut rt, "hi @");
    assert_eq!(lit(&rt).as_deref(), Some("ada"));
    let first = place(&rt, "people-popup");
    typed(&mut rt, "al");
    assert_eq!(lit(&rt).as_deref(), Some("alan"));
    assert_active(&rt, "people-option-alan");
    let later = place(&rt, "people-popup");
    assert!((first[0] - later[0]).abs() < 1.0, "{first:?} {later:?}");
    let [x, y, ..] = place(&rt, "edit");
    assert!(first[0] > x + 5.0 && first[1] > y);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "hi @alan ");
    assert!(!is_open(&rt));
    rt.state.edit.undo();
    assert_eq!(rt.state.edit.text, "hi @al");
}

#[test]
fn the_list_follows_text_that_wraps() {
    let mut rt = app("");
    typed(&mut rt, "@");
    let first = place(&rt, "people-popup");
    key(&mut rt, Key::Escape);
    typed(&mut rt, " a much longer line of text @");
    let wrapped = place(&rt, "people-popup");
    assert!(wrapped[1] > first[1] + 10.0, "{first:?} {wrapped:?}");
}

#[test]
fn a_choice_can_become_a_token() {
    let mut rt = app("");
    rt.state.token = true;
    typed(&mut rt, "ask @");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Tab);
    typed(&mut rt, "and @g");
    key(&mut rt, Key::Enter);
    assert_eq!(
        value(&rt.state.edit).encode(),
        "ask [@Ada Lovelace](person:alan) and [@Ada Lovelace](person:grace) "
    );
    rt.state.edit.undo();
    assert_eq!(
        value(&rt.state.edit).encode(),
        "ask [@Ada Lovelace](person:alan) and @g"
    );
}

#[test]
fn keys_reach_the_editor_while_no_option_is_lit() {
    let mut rt = app("");
    typed(&mut rt, "@barbara");
    assert!(is_open(&rt));
    assert_eq!(lit(&rt), None);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "@barbara\n");
    assert!(!is_open(&rt));
}

#[test]
fn escape_closes_it_once_and_a_shortcut_opens_it_again() {
    let mut rt = app("");
    typed(&mut rt, "@a");
    key(&mut rt, Key::Escape);
    assert!(!is_open(&rt));
    assert_eq!(rt.state.escapes, 0);
    typed(&mut rt, "l");
    assert!(!is_open(&rt));
    chord(
        &mut rt,
        " ",
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    assert_eq!(lit(&rt).as_deref(), Some("alan"));
    key(&mut rt, Key::Escape);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.escapes, 1);
    assert_eq!(rt.state.edit.text, "@al");
}

#[test]
fn a_press_chooses_and_keeps_focus_in_the_text() {
    let mut rt = app("");
    typed(&mut rt, "@");
    click(&mut rt, "people-option-alan");
    assert_eq!(rt.state.edit.text, "@alan ");
    assert!(rt.state.edit.focused);
    typed(&mut rt, "@");
    click(&mut rt, "people-option-barbara");
    assert!(is_open(&rt));
}

#[test]
fn a_refused_choice_leaves_the_text() {
    let mut rt = app("");
    rt.state.refuse = true;
    typed(&mut rt, "@a");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "@a");
    assert!(!is_open(&rt));
}

#[test]
fn rows_can_go_while_the_list_is_open() {
    let mut rt = app("");
    typed(&mut rt, "@");
    key(&mut rt, Key::Up);
    assert_eq!(lit(&rt).as_deref(), Some("grace"));
    rt.update(|s, tx| {
        s.count = 2;
        send(s, Input::RowsChanged, tx);
    });
    rt.frame(0.0);
    assert_eq!(lit(&rt).as_deref(), Some("ada"));
}

#[test]
fn leaving_the_text_or_the_trigger_closes_it() {
    let mut rt = app("");
    typed(&mut rt, "x @a");
    for _ in 0..3 {
        key(&mut rt, Key::Left);
    }
    assert!(!is_open(&rt));
    key(&mut rt, Key::End);
    key(&mut rt, Key::Backspace);
    assert!(is_open(&rt));
    rt.update(|_, tx| tx.focus("away", false));
    rt.frame(0.0);
    assert!(!is_open(&rt));
}

#[test]
fn undo_and_earlier_text_do_not_open_it() {
    let mut rt = app("@a");
    assert!(!is_open(&rt));
    typed(&mut rt, "x");
    key(&mut rt, Key::Escape);
    chord(
        &mut rt,
        "z",
        Mods {
            cmd: true,
            ..Mods::default()
        },
    );
    assert_eq!(rt.state.edit.text, "@a");
    assert!(!is_open(&rt));
}
