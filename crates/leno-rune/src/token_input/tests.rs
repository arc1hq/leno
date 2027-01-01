use super::{Token, TokenText, editor, look, offset, replace, value};
use crate::input::{
    self,
    support::{key, runtime},
};
use rune::{Cx, El, Key, PillStyle, Runtime, TextEdit, TextStyle, Tx, text_input};

fn held(edit: &TextEdit) -> String {
    value(edit).encode().replace("[@Ada](person:1)", "@")
}

fn decode(text: &str) -> TokenText {
    TokenText::decode(&text.replace('@', "[@Ada](person:1)"))
}

fn ada() -> Token {
    Token::new("person", "1", "Ada")
}

#[test]
fn text_and_tokens_survive_the_editor() {
    for text in ["", "plain", "@", "@@", "a @ b\n@ c", "é@é"] {
        let edit = editor(decode(text));
        assert_eq!(held(&edit), text);
        assert_eq!(edit.history_len(), (0, 0));
    }
    let unnamed = editor(Token::new("file", "a:b", ""));
    assert_eq!(unnamed.text, "a:b");
    assert_eq!(
        value(&unnamed).tokens().next(),
        Some((0, &Token::new("file", "a:b", "a:b")))
    );
}

#[test]
fn a_range_of_the_value_is_replaced_in_one_undo_step() {
    let mut edit = editor(decode("@ and @ @ok"));
    let text = value(&edit).text().to_owned();
    let start = text.len() - 2;
    replace(&mut edit, start..text.len(), "fine");
    assert_eq!(held(&edit), "@ and @ @fine");
    replace(&mut edit, 0..3, "you");
    assert_eq!(held(&edit), "you and @ @fine");
    assert_eq!(edit.range(), (3, 3));
    replace(&mut edit, 4..7, ada());
    assert_eq!(held(&edit), "you @ @ @fine");
    edit.undo();
    assert_eq!(held(&edit), "you and @ @fine");
    edit.undo();
    edit.undo();
    assert_eq!(held(&edit), "@ and @ @ok");
    edit.redo();
    assert_eq!(held(&edit), "@ and @ @fine");
}

#[test]
fn offsets_count_each_token_once() {
    let edit = editor(decode("a @ b"));
    assert_eq!(edit.text, "a Ada b");
    assert_eq!([0, 2, 5, 7].map(|at| offset(&edit, at)), [0, 2, 5, 7]);
    let long = editor(Token::new("person", "1", "Ada Lovelace"));
    assert_eq!(offset(&long, 12), 3);
}

struct State {
    edit: TextEdit,
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let element = text_input(&s.edit, TextStyle::new(14.0, 400.0))
        .key("edit")
        .size(240.0, 60.0);
    let element = input::textarea(element, |s: &mut State| &mut s.edit, |_, _, _: &mut Tx| {});
    look(element, &s.edit, |_| PillStyle::new())
}

fn app(text: &str) -> Runtime<State> {
    let edit = editor(decode(text));
    let mut rt = runtime(State { edit }, view);
    rt.update(|_, tx| tx.focus("edit", false));
    rt.frame(0.0);
    rt
}

#[test]
fn keys_pass_and_delete_a_token_whole() {
    let mut rt = app("a @ b");
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.edit.range(), (5, 5));
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.edit.range(), (2, 2));
    key(&mut rt, Key::Delete);
    assert_eq!(held(&rt.state.edit), "a  b");
    rt.state.edit.undo();
    assert_eq!(held(&rt.state.edit), "a @ b");
}

#[test]
fn typing_beside_a_token_stays_outside_it() {
    let mut rt = app("@");
    key(&mut rt, Key::Text("s".into()));
    assert_eq!(held(&rt.state.edit), "@s");
    key(&mut rt, Key::Home);
    key(&mut rt, Key::Text("x".into()));
    assert_eq!(held(&rt.state.edit), "x@s");
}
