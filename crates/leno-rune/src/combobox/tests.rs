use super::*;
use crate::listbox::tests::{assert_active, click, key, runtime};
use rune::{Cx, Key, Runtime, TextStyle, col, el, row, text, text_input};

fn rows() -> [Row<'static, String>; 4] {
    ["Bug", "Design", "Docs", "Research"]
        .map(|label| Row::Item(Item::new(label.to_lowercase(), label).enabled(label != "Research")))
}

struct State {
    model: Model,
    changes: usize,
    submits: usize,
}

fn get(s: &mut State) -> &mut Model {
    &mut s.model
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let send = |s: &mut State, input, tx: &mut Tx| {
        if s.model.on("tags", input, &rows(), tx) {
            s.changes += 1;
        }
    };
    let input = text_input(s.model.edit(), TextStyle::new(14.0, 400.0)).size(160.0, 30.0);
    let drawn = !s.model.shown(&rows()).empty();
    let mut line = row().key("tags-box");
    for (at, key) in s.model.chosen().iter().enumerate() {
        let part = row().key(chip_key("tags", key)).child(text(key.as_str()));
        line = line.child(action(part, "tags", remove(at), send));
    }
    line = line
        .child(
            control(input, "tags", &s.model, drawn, get, send)
                .chain_on_submit(|s: &mut State, _| s.submits += 1),
        )
        .child(action(
            el().key("toggle").size(20.0, 20.0),
            "tags",
            Input::TriggerPress,
            send,
        ));
    let root = crate::overlay::root(col().w_full().h_full()).child(line);
    let root = root.child(el().key("away").size(30.0, 30.0).focusable(true));
    if !s.model.is_open() {
        return root;
    }
    let mut list = col().w(180.0);
    for row in s.model.shown(&rows()).rows() {
        if let Row::Item(entry) = row {
            let line = el().size(170.0, 24.0);
            list = list.child(item(line, "tags", entry, &s.model, get, send));
        }
    }
    root.child(popup(
        super::list(list, "tags", &s.model, send),
        "tags",
        4.0,
    ))
}

fn app(model: Model) -> Runtime<State> {
    let mut rt = runtime(
        State {
            model,
            changes: 0,
            submits: 0,
        },
        view,
    );
    rt.update(|_, tx| tx.focus("tags", true));
    rt.frame(0.0);
    rt
}

fn typed(rt: &mut Runtime<State>, value: &str) {
    for c in value.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

fn multiple(chosen: &[&str]) -> Runtime<State> {
    app(Model::multiple(
        chosen.iter().map(|&key| key.into()).collect(),
    ))
}

#[test]
fn typing_filters_and_return_picks_the_first_match() {
    let mut rt = app(Model::single(Some("bug".into()), &rows()));
    assert_eq!(rt.state.model.edit().text, "Bug");
    rt.state.model.edit.set_selection(0, 3);
    typed(&mut rt, "do");
    assert!(rt.state.model.is_open());
    assert_active(&rt, "tags-option-docs");
    assert!(rt.find("tags-option-bug").is_none());
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.model.chosen(), ["docs"]);
    assert_eq!(rt.state.model.edit().text, "Docs");
    assert!(!rt.state.model.is_open());
    assert_eq!((rt.state.changes, rt.state.submits), (1, 0));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.submits, 1);
}

#[test]
fn leaving_restores_the_chosen_label() {
    let mut rt = app(Model::single(Some("bug".into()), &rows()));
    typed(&mut rt, "zzz");
    rt.update(|_, tx| tx.focus("away", true));
    rt.frame(0.0);
    assert!(!rt.state.model.is_open());
    assert_eq!(rt.state.model.edit().text, "Bug");
    assert_eq!(rt.state.changes, 0);
}

#[test]
fn escape_is_taken_only_while_it_has_something_to_close() {
    let mut rt = app(Model::single(Some("bug".into()), &rows()));
    key(&mut rt, Key::Down);
    assert!(rt.state.model.is_open());
    key(&mut rt, Key::Escape);
    assert!(!rt.state.model.is_open());
    assert_eq!(rt.presented_focus_key(), Some("tags"));
}

#[test]
fn presses_choose_several_and_keep_focus_in_the_text() {
    let mut rt = multiple(&["design"]);
    click(&mut rt, "toggle");
    assert!(rt.state.model.is_open());
    click(&mut rt, "tags-option-docs");
    click(&mut rt, "tags-option-design");
    click(&mut rt, "tags-option-research");
    assert_eq!(rt.state.model.chosen(), ["docs"]);
    assert!(rt.state.model.is_open());
    assert_eq!(rt.presented_focus_key(), Some("tags"));
    click(&mut rt, "toggle");
    assert!(!rt.state.model.is_open());
    rt.frame(1.0);
    click(&mut rt, "tags-chip-docs");
    assert_eq!(rt.state.model.chosen(), [""; 0]);
    assert_eq!(rt.presented_focus_key(), Some("tags"));
}

#[test]
fn arrow_keys_walk_the_chips_from_the_start_of_the_text() {
    let mut rt = multiple(&["bug", "design", "docs"]);
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.model.chip(), Some(2));
    assert_active(&rt, "tags-chip-docs");
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Delete);
    assert_eq!(rt.state.model.chosen(), ["bug", "docs"]);
    assert_eq!(rt.state.model.chip(), Some(1));
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.model.chip(), None);
    key(&mut rt, Key::Backspace);
    assert_eq!(rt.state.model.chosen(), ["bug"]);
    key(&mut rt, Key::Left);
    typed(&mut rt, "de");
    assert_eq!(rt.state.model.chip(), None);
    assert_eq!(rt.state.model.edit().text, "de");
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.model.chip(), None);
}

#[test]
fn free_text_keeps_what_was_typed_and_lights_nothing_before_an_arrow_key() {
    let mut rt = app(Model::free(""));
    click(&mut rt, "tags");
    assert!(!rt.state.model.is_open());
    typed(&mut rt, "d");
    assert!(rt.state.model.is_open());
    assert_eq!(rt.state.model.highlight(), None);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.model.text(), "Docs");
    assert_eq!(rt.state.model.edit().text, "Docs");
    typed(&mut rt, "x");
    rt.update(|_, tx| tx.focus("away", true));
    rt.frame(0.0);
    assert_eq!(rt.state.model.text(), "Docsx");
    assert_eq!(rt.state.changes, 3);
}

#[test]
fn a_choice_keeps_its_label_while_a_server_leaves_it_out() {
    let model = Model::single(Some("bug".into()), &rows());
    let mut rt = app(model.matching(Matching::External));
    rt.update(|s, tx| {
        let found = [Row::Item(Item::new("other".to_owned(), "Other"))];
        for input in [
            Input::Edit("oth".into()),
            Input::RowsChanged,
            Input::OutsidePress,
        ] {
            s.model.on("tags", input, &found, tx);
        }
        assert_eq!(s.model.text(), "Bug");
        assert_eq!(s.model.label("bug", &found), Some("Bug"));
        s.model.set(vec!["other".into()], &found);
        s.model.set(vec!["other".into()], &[]);
        assert_eq!(s.model.text(), "Other");
    });
}

#[test]
fn return_submits_text_whose_suggestions_are_not_drawn() {
    let mut rt = app(Model::free(""));
    typed(&mut rt, "q");
    assert!(rt.state.model.is_open());
    key(&mut rt, Key::Enter);
    assert!(!rt.state.model.is_open());
    assert_eq!((rt.state.model.text(), rt.state.submits), ("q", 1));
}
