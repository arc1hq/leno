use super::*;
use crate::listbox::tests::{key, runtime};
use rune::{Cx, Ime, Mods, Runtime, TextStyle, el, row, text_input};

const LIMITED: Number = Number::new().range(1.0, 12.0);
const MONEY: Number = Number::new()
    .range(0.0, f64::INFINITY)
    .step(50.0)
    .decimals(2)
    .grouped();

struct State {
    model: Model,
    number: Number,
    events: Vec<Event>,
}

fn get(s: &mut State) -> &mut Model {
    &mut s.model
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let send = |s: &mut State, event, _: &mut Tx| s.events.push(event);
    let input = text_input(s.model.edit(), TextStyle::new(14.0, 400.0))
        .key("n")
        .size(100.0, 30.0);
    let part = |key: &str| el().key(key).size(30.0, 30.0);
    row()
        .child(stepper(
            part("less"),
            Step::Down,
            &s.model,
            s.number,
            get,
            send,
        ))
        .child(control(input, &s.model, s.number, get, send))
        .child(stepper(
            part("more"),
            Step::Up,
            &s.model,
            s.number,
            get,
            send,
        ))
        .child(part("away").focusable(true))
}

fn app(value: Option<f64>, number: Number) -> Runtime<State> {
    runtime(
        State {
            model: Model::new(value, number),
            number,
            events: Vec::new(),
        },
        view,
    )
}

fn focus(rt: &mut Runtime<State>, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, true));
    rt.frame(0.0);
}

fn typed(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

fn select_all(rt: &mut Runtime<State>) {
    let end = rt.state.model.edit.text.len();
    rt.state.model.edit.set_selection(0, end);
}

fn changes(rt: &mut Runtime<State>) -> Vec<Option<f64>> {
    std::mem::take(&mut rt.state.events)
        .into_iter()
        .filter_map(|event| match event {
            Event::Change(value) => Some(value),
            Event::Focus(_) | Event::Submit => None,
        })
        .collect()
}

#[test]
fn keys_step_and_page_within_the_limits() {
    let mut rt = app(Some(2.0), LIMITED);
    focus(&mut rt, "n");
    key(&mut rt, Key::Up);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::PageUp);
    key(&mut rt, Key::PageUp);
    assert_eq!(
        changes(&mut rt),
        [Some(3.0), Some(2.0), Some(11.0), Some(12.0)]
    );
    rt.key(KeyEvent {
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
        key: Key::Down,
    });
    rt.frame(0.0);
    assert_eq!(rt.state.model.value(), Some(11.0));
    assert_eq!(rt.state.model.edit.text, "11");
}

#[test]
fn typing_settles_once_on_return_or_blur() {
    let mut rt = app(Some(1250.0), MONEY);
    assert_eq!(rt.state.model.edit.text, "1,250.00");
    focus(&mut rt, "n");
    select_all(&mut rt);
    typed(&mut rt, "12.345");
    assert_eq!(rt.state.model.edit.text, "12.345");
    assert_eq!(changes(&mut rt), []);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.events, [Event::Change(Some(12.35)), Event::Submit]);
    assert_eq!(rt.state.model.edit.text, "12.35");
    rt.state.events.clear();
    select_all(&mut rt);
    typed(&mut rt, "7000");
    focus(&mut rt, "away");
    assert_eq!(changes(&mut rt), [Some(7000.0)]);
    assert_eq!(rt.state.model.edit.text, "7,000.00");
    focus(&mut rt, "n");
    focus(&mut rt, "away");
    assert_eq!(changes(&mut rt), []);
}

#[test]
fn refused_text_leaves_the_field_and_caret_alone() {
    let mut rt = app(Some(5.0), LIMITED);
    focus(&mut rt, "n");
    rt.state.model.edit.set_caret(1);
    typed(&mut rt, "x-");
    assert_eq!(rt.state.model.edit.text, "5");
    assert_eq!(rt.state.model.edit.range(), (1, 1));
    rt.paste("ten");
    rt.frame(0.0);
    assert_eq!(rt.state.model.edit.text, "5");
    rt.ime(Ime::Preedit("い".into(), None, vec![]));
    rt.frame(0.0);
    assert!(rt.state.model.edit.is_composing());
    rt.ime(Ime::Commit("い".into()));
    rt.frame(0.0);
    assert_eq!(rt.state.model.edit.text, "5");
}

#[test]
fn a_step_starts_from_the_typed_text() {
    let mut rt = app(Some(2.0), LIMITED);
    focus(&mut rt, "n");
    select_all(&mut rt);
    typed(&mut rt, "8");
    key(&mut rt, Key::Up);
    assert_eq!(changes(&mut rt), [Some(9.0)]);
}

#[test]
fn a_held_button_repeats_until_the_limit_without_taking_focus() {
    let mut rt = app(Some(8.0), LIMITED);
    focus(&mut rt, "n");
    let (x, y) = rt.find("more").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.model.value(), Some(9.0));
    rt.frame(0.49);
    assert_eq!(rt.state.model.value(), Some(9.0));
    rt.frame(0.02);
    assert_eq!(rt.state.model.value(), Some(10.0));
    for _ in 0..20 {
        rt.frame(0.03);
    }
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        changes(&mut rt),
        [Some(9.0), Some(10.0), Some(11.0), Some(12.0)]
    );
    assert_eq!(rt.presented_focus_key(), Some("n"));
    rt.click("less");
    rt.frame(0.0);
    assert_eq!(changes(&mut rt), [Some(11.0)]);
    for _ in 0..3 {
        crate::listbox::tests::click(&mut rt, "less");
    }
    assert_eq!(rt.state.model.value(), Some(8.0));
}

#[test]
fn the_field_reports_its_range_and_only_the_text_takes_tab() {
    let mut rt = app(Some(1.0), LIMITED);
    let tree = rt.accessibility_tree();
    let node = |id: &str| {
        let found = tree.nodes.iter().find(|(_, n)| n.author_id() == Some(id));
        &found.unwrap().1
    };
    let field = node("n");
    assert_eq!(field.numeric_value(), Some(1.0));
    assert_eq!(field.min_numeric_value(), Some(1.0));
    assert_eq!(field.max_numeric_value(), Some(12.0));
    assert!(node("less").is_disabled());
    assert!(!node("more").is_disabled());
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("n"));
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("away"));
}

#[test]
fn a_press_that_ends_elsewhere_leaves_the_next_activation_alone() {
    let mut rt = app(Some(5.0), LIMITED);
    let (x, y) = rt.find("more").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    rt.pointer_move(x, y + 200.0);
    rt.pointer_up(x, y + 200.0);
    rt.frame(0.0);
    assert_eq!(changes(&mut rt), [Some(6.0)]);
    assert!(rt.accessibility_action("less", rune::rune_a11y::Action::Click, None));
    rt.frame(0.0);
    assert_eq!(changes(&mut rt), [Some(5.0)]);
}
