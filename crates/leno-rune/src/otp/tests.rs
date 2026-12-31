use super::*;
use crate::listbox::tests::{key, runtime};
use rune::{Cx, Ime, Mods, Runtime, TextStyle, row, text_input};

struct State {
    model: Model,
    rules: Rules,
    events: Vec<Event>,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test offsets are small and positive"
)]
fn view(s: &State, _: &mut Cx<State>) -> El {
    let input = text_input(s.model.edit(), TextStyle::new(14.0, 400.0)).size(120.0, 30.0);
    row().child(control(
        input,
        "code",
        s.rules,
        |x, _| (x / 20.0) as usize,
        |s: &mut State| &mut s.model,
        |s: &mut State, event, _| s.events.push(event),
    ))
}

fn app(value: &str, rules: Rules) -> Runtime<State> {
    let mut rt = runtime(
        State {
            model: Model::new(value),
            rules,
            events: Vec::new(),
        },
        view,
    );
    rt.update(|_, tx| tx.focus("code", true));
    rt.frame(0.0);
    rt.state.events.clear();
    rt
}

fn typed(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

fn at(rt: &Runtime<State>) -> (String, usize) {
    let model = &rt.state.model;
    (model.value().to_owned(), model.active(rt.state.rules))
}

#[test]
fn typing_fills_slots_and_reports_completion_once() {
    let mut rt = app("", Rules::default());
    typed(&mut rt, "12x345");
    assert_eq!(at(&rt), ("12345".into(), 5));
    assert!(!rt.state.events.contains(&Event::Complete("12345".into())));
    rt.state.events.clear();
    typed(&mut rt, "6");
    assert_eq!(
        rt.state.events,
        [
            Event::Change("123456".into()),
            Event::Complete("123456".into())
        ]
    );
    rt.state.events.clear();
    typed(&mut rt, "x");
    assert_eq!(at(&rt), ("123456".into(), 5));
    assert_eq!(rt.state.events, []);
}

#[test]
fn keys_move_overwrite_and_erase_by_slot() {
    let mut rt = app("1234", Rules::default());
    key(&mut rt, Key::Home);
    assert_eq!(at(&rt).1, 0);
    typed(&mut rt, "9");
    assert_eq!(at(&rt), ("9234".into(), 1));
    typed(&mut rt, "2");
    assert_eq!(at(&rt), ("9234".into(), 2));
    key(&mut rt, Key::Delete);
    assert_eq!(at(&rt), ("924".into(), 2));
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Right);
    assert_eq!(at(&rt).1, 3);
    key(&mut rt, Key::Backspace);
    assert_eq!(at(&rt), ("92".into(), 2));
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Backspace);
    assert_eq!(at(&rt), ("2".into(), 0));
    key(&mut rt, Key::End);
    assert_eq!(at(&rt).1, 1);
}

#[test]
fn a_paste_spreads_and_drops_what_the_code_refuses() {
    let mut rt = app("", Rules::default());
    rt.paste("12-34 56");
    rt.frame(0.0);
    assert_eq!(at(&rt), ("123456".into(), 5));
    assert_eq!(
        rt.state.events,
        [
            Event::Change("123456".into()),
            Event::Complete("123456".into())
        ]
    );
    let mut rt = app("12", Rules::default());
    rt.paste("abc");
    rt.frame(0.0);
    assert_eq!(at(&rt), ("12".into(), 2));
    assert_eq!(rt.state.events, []);
}

#[test]
fn an_input_method_or_autofill_can_write_the_whole_code() {
    let mut rt = app("", Rules::default());
    rt.ime(Ime::Preedit("48".into(), None, vec![]));
    rt.frame(0.0);
    assert_eq!(rt.state.model.value(), "");
    rt.ime(Ime::Commit("4815".into()));
    rt.frame(0.0);
    assert_eq!(at(&rt), ("4815".into(), 4));
    let end = rt.state.model.edit.text.len();
    rt.state.model.edit.set_selection(0, end);
    rt.ime(Ime::Commit("987654".into()));
    rt.frame(0.0);
    assert_eq!(at(&rt), ("987654".into(), 5));
    assert_eq!(
        rt.state.events.last(),
        Some(&Event::Complete("987654".into()))
    );
}

#[test]
fn select_all_then_backspace_empties_the_code() {
    let mut rt = app("1234", Rules::default());
    rt.key(KeyEvent {
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
        key: Key::Text("a".into()),
    });
    rt.frame(0.0);
    key(&mut rt, Key::Backspace);
    assert_eq!(at(&rt), (String::new(), 0));
}

#[test]
fn a_press_lands_no_further_than_the_first_empty_slot() {
    let mut rt = app("12", Rules::default());
    let ([x, y, _, h], _) = rt.presented("code").unwrap();
    for (offset, slot) in [(110.0, 2), (5.0, 0), (30.0, 1)] {
        rt.pointer_move(x + offset, y + h / 2.0);
        rt.pointer_down(x + offset, y + h / 2.0);
        rt.pointer_up(x + offset, y + h / 2.0);
        rt.frame(0.0);
        assert_eq!(at(&rt).1, slot);
    }
    assert_eq!(rt.presented_focus_key(), Some("code"));
}

#[test]
fn a_masked_code_stays_out_of_debug_output_and_the_accessibility_tree() {
    let rules = Rules {
        masked: true,
        ..Rules::default()
    };
    let mut rt = app("", rules);
    typed(&mut rt, "4821");
    assert_eq!(rt.state.model.value(), "4821");
    assert!(!format!("{:?}", rt.state.model.edit()).contains("4821"));
    let tree = rt.accessibility_tree();
    assert!(!format!("{tree:?}").contains("4821"));
    let rt = app("4821", Rules::default());
    let tree = rt.accessibility_tree();
    let field = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("code"));
    assert_eq!(field.unwrap().1.value(), Some("4821"));
}
