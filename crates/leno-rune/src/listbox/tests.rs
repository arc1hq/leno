use super::*;
use rune::{Cx, Env, Runtime, TextStyle, col, row, text_input};

pub(crate) fn runtime<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (440.0, 360.0), Env::default());
    rt.frame(0.0);
    rt
}

pub(crate) fn key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

pub(crate) fn hover<S: 'static>(rt: &mut Runtime<S>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

pub(crate) fn click<S: 'static>(rt: &mut Runtime<S>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn field(edit: &TextEdit) -> El {
    text_input(edit, TextStyle::new(14.0, 400.0))
        .size(180.0, 32.0)
        .label("Search")
}

fn rows() -> [Row<'static, u8>; 3] {
    [
        Row::Item(Item::new(1, "Pear")),
        Row::Item(Item::new(2, "Peach").enabled(false)),
        Row::Item(Item::new(3, "Apple")),
    ]
}

pub(crate) fn assert_active<S: 'static>(rt: &Runtime<S>, target: &str) {
    let tree = rt.accessibility_tree();
    assert!(
        tree.nodes.iter().any(|(_, node)| {
            node.active_descendant().is_some_and(|active| {
                tree.nodes
                    .iter()
                    .any(|(id, n)| *id == active && n.author_id() == Some(target))
            })
        }),
        "expected active descendant {target}"
    );
}

struct State {
    list: Listbox<u8>,
    chosen: Choice<u8>,
    edit: TextEdit,
    query: String,
}

impl State {
    fn new() -> Self {
        Self {
            list: Listbox::stopping(),
            chosen: Choice::multiple(vec![]),
            edit: TextEdit::new(""),
            query: String::new(),
        }
    }

    fn filtered(&self) -> Filtered<'static, u8> {
        Filter::Contains.apply(&rows(), &self.query)
    }

    fn handle(&mut self, event: Event<u8>, _: &mut Tx) {
        let rows = self.filtered();
        match event {
            Event::Input(input, mods) => {
                self.list.select(
                    input,
                    &rows.collection(),
                    &mut self.chosen,
                    Policy::default(),
                    mods,
                    |_| true,
                );
            }
            Event::SelectAll => {
                rows.toggle_all(None, &mut self.chosen, |_| true);
            }
            Event::Edit(text) => {
                self.query = text;
                self.list.hold(None);
            }
            Event::Focus(_) => {}
        }
    }

    fn items(&self) -> El {
        let mut panel = col().w(180.0);
        for entry in self.filtered().rows() {
            if let Row::Item(entry) = entry {
                panel = panel.child(item(
                    row().size(180.0, 32.0),
                    "fruit",
                    entry,
                    self.chosen.is_chosen(&entry.key),
                    Self::handle,
                ));
            }
        }
        panel
    }
}

#[test]
fn typeahead_and_pointer_skip_disabled_and_keep_the_list_as_tab_stop() {
    let mut rt = runtime(State::new(), |s, _| {
        surface(
            s.items(),
            "fruit",
            Mode::Multiple,
            s.list.held(),
            State::handle,
        )
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("a".into()));
    assert_active(&rt, "fruit-option-3");
    key(&mut rt, Key::Enter);
    click(&mut rt, "fruit-option-2");
    assert_eq!(rt.state.chosen.value(), &[3]);
    hover(&mut rt, "fruit-option-1");
    assert_eq!(rt.state.list.held(), Some(&1));
    click(&mut rt, "fruit-option-1");
    assert_eq!(rt.state.chosen.value(), &[3, 1]);
    assert_eq!(rt.presented_focus_key(), Some("fruit-list"));
}

#[test]
fn search_edits_and_activates_visible_rows_without_moving_focus() {
    let mut rt = runtime(State::new(), |s, _| {
        col()
            .child(search(
                field(&s.edit),
                "fruit",
                s.list.held(),
                |s: &mut State| &mut s.edit,
                State::handle,
            ))
            .child(list(s.items(), "fruit", Mode::Multiple))
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("pl".into()));
    assert!(rt.find("fruit-option-1").is_none());
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen.value(), &[3]);
    assert_eq!(rt.presented_focus_key(), Some("fruit"));
}

#[test]
fn range_and_select_all_modifiers_operate_only_on_enabled_rows() {
    let mut rt = runtime(State::new(), |s, _| {
        surface(
            s.items(),
            "fruit",
            Mode::Multiple,
            s.list.held(),
            State::handle,
        )
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    let mut shifted = KeyEvent::from(Key::Down);
    shifted.mods.shift = true;
    rt.key(shifted);
    rt.frame(0.0);
    assert_eq!(rt.state.chosen.value(), &[1, 3]);
    let mut all = KeyEvent::from(Key::Command('a'));
    all.mods.cmd = true;
    rt.key(all);
    rt.frame(0.0);
    assert_eq!(rt.state.chosen.value(), Vec::<u8>::new());
}

#[test]
fn space_activates_when_it_cannot_continue_typeahead() {
    let mut rt = runtime(State::new(), |s, _| {
        surface(
            s.items(),
            "fruit",
            Mode::Multiple,
            s.list.held(),
            State::handle,
        )
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("a".into()));
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.chosen.value(), &[3]);
}

#[test]
fn host_can_intercept_enter_while_search_keeps_arrow_navigation() {
    let mut rt = runtime(State::new(), |s, _| {
        let input = field(&s.edit).on_input_key(|_: &mut State, ev, _| ev.key == Key::Enter);
        col()
            .child(search(
                input,
                "fruit",
                s.list.held(),
                |s: &mut State| &mut s.edit,
                State::handle,
            ))
            .child(list(s.items(), "fruit", Mode::Multiple))
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    assert_active(&rt, "fruit-option-1");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen.value(), Vec::<u8>::new());
}
