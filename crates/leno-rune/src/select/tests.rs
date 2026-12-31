use super::*;
use crate::listbox::tests::{assert_active, click, hover, key, runtime};
use rune::{Cx, col, row};

#[derive(Default)]
struct State {
    select: Select,
    chosen: Option<usize>,
    focused: bool,
    shortcut: bool,
}

impl State {
    fn items(&self) -> [Item<'static>; 3] {
        let labels = ["Pear", "Peach", "Apple"];
        std::array::from_fn(|at| Item {
            label: labels[at],
            enabled: at != 1,
            chosen: self.chosen == Some(at),
        })
    }

    fn handle(&mut self, input: Input, tx: &mut Tx) {
        let list = List {
            items: &self.items(),
            mode: Mode::Single,
            read_only: false,
        };
        if let Act::Choose { at, .. } = self.select.on(input, list, Ms::secs(tx.clock())) {
            self.chosen = Some(at);
        }
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let button = trigger(
        row().size(160.0, 30.0).label("Fruit"),
        "fruit",
        &s.select,
        State::handle,
    );
    let root = crate::overlay::root(col().w_full().h_full())
        .child(button)
        .child(row().key("next").size(80.0, 24.0).focusable(true));
    if !s.select.is_open() {
        return root;
    }
    let mut panel = col().w(160.0);
    for (at, entry) in s.items().into_iter().enumerate() {
        panel = panel.child(item(
            row().size(160.0, 30.0),
            "fruit",
            at,
            entry,
            State::handle,
        ));
    }
    root.child(popup(panel, "fruit", Mode::Single, 0.0))
}

#[test]
fn closed_search_and_open_navigation_keep_focus_until_tab() {
    let mut rt = runtime(State::default(), view);
    key(&mut rt, RuneKey::Tab);
    key(&mut rt, RuneKey::Text("a".into()));
    assert_eq!(rt.state.chosen, Some(2));
    assert!(!rt.state.select.is_open());
    key(&mut rt, RuneKey::Down);
    assert_active(&rt, "fruit-option-2");
    key(&mut rt, RuneKey::Up);
    key(&mut rt, RuneKey::Enter);
    assert_eq!(rt.state.chosen, Some(0));
    assert_eq!(rt.presented_focus_key(), Some("fruit"));
    key(&mut rt, RuneKey::Enter);
    key(&mut rt, RuneKey::Tab);
    assert_eq!(rt.presented_focus_key(), Some("next"));
    assert_eq!(rt.state.select.reason(), Reason::FocusOut);
    assert!(!rt.state.select.is_open());
}

#[test]
fn pointer_picks_and_dismissal_do_not_confuse_highlight_with_selection() {
    let mut rt = runtime(State::default(), view);
    click(&mut rt, "fruit");
    hover(&mut rt, "fruit-option-2");
    assert_active(&rt, "fruit-option-2");
    click(&mut rt, "fruit-option-1");
    assert!(rt.state.select.is_open());
    click(&mut rt, "fruit-option-2");
    assert_eq!(rt.state.chosen, Some(2));
    click(&mut rt, "fruit");
    key(&mut rt, RuneKey::Escape);
    assert_eq!(rt.state.select.reason(), Reason::EscapeKey);
    click(&mut rt, "fruit");
    rt.pointer_down(350.0, 310.0);
    rt.pointer_up(350.0, 310.0);
    rt.frame(0.0);
    assert!(!rt.state.select.is_open());
    assert_eq!(rt.state.select.reason(), Reason::OutsidePress);
}

#[test]
fn space_activates_after_opening_from_closed_typeahead() {
    let mut rt = runtime(State::default(), view);
    key(&mut rt, RuneKey::Tab);
    key(&mut rt, RuneKey::Text("a".into()));
    key(&mut rt, RuneKey::Down);
    key(&mut rt, RuneKey::Up);
    key(&mut rt, RuneKey::Text(" ".into()));
    assert_eq!(rt.state.chosen, Some(0));
    assert!(!rt.state.select.is_open());
}

#[test]
fn leaving_an_option_clears_the_active_descendant() {
    let mut rt = runtime(State::default(), view);
    click(&mut rt, "fruit");
    hover(&mut rt, "fruit-option-2");
    hover(&mut rt, "fruit");
    assert_eq!(rt.state.select.highlight(), None);
    assert_eq!(rt.state.select.active(), None);
}

#[test]
fn home_and_end_open_at_the_enabled_edges_even_with_a_selection() {
    let mut rt = runtime(State::default(), view);
    key(&mut rt, RuneKey::Tab);
    key(&mut rt, RuneKey::End);
    assert_active(&rt, "fruit-option-2");
    key(&mut rt, RuneKey::Enter);
    key(&mut rt, RuneKey::Home);
    assert_active(&rt, "fruit-option-0");
    assert_eq!(rt.state.chosen, Some(2));
}

#[test]
fn space_opens_when_it_cannot_continue_closed_typeahead() {
    let mut rt = runtime(State::default(), view);
    key(&mut rt, RuneKey::Tab);
    key(&mut rt, RuneKey::Text("a".into()));
    key(&mut rt, RuneKey::Text(" ".into()));
    assert!(rt.state.select.is_open());
    assert_active(&rt, "fruit-option-2");
}

#[derive(Default)]
struct Dynamic {
    select: Select,
    keys: Vec<u8>,
    chosen: Option<u8>,
}

impl Dynamic {
    fn items(&self) -> Vec<Item<'static>> {
        self.keys
            .iter()
            .map(|key| Item {
                label: "Match",
                enabled: true,
                chosen: Some(*key) == self.chosen,
            })
            .collect()
    }

    fn handle(&mut self, input: Input, tx: &mut Tx) {
        let list = List {
            items: &self.items(),
            mode: Mode::Single,
            read_only: false,
        };
        if let Act::Choose { at, .. } = self.select.on(input, list, Ms::secs(tx.clock())) {
            self.chosen = Some(self.keys[at]);
        }
    }

    fn replace(&mut self, keys: Vec<u8>, tx: &mut Tx) {
        let old = std::mem::replace(&mut self.keys, keys);
        let list = List {
            items: &self.items(),
            mode: Mode::Single,
            read_only: false,
        };
        reconcile(&mut self.select, "pick", &old, &self.keys, list, tx);
    }
}

fn dynamic() -> rune::Runtime<Dynamic> {
    runtime(
        Dynamic {
            keys: vec![1, 2],
            ..Dynamic::default()
        },
        |s, _| {
            let field = trigger(
                row().size(160., 30.).label("Match"),
                "pick",
                &s.select,
                Dynamic::handle,
            );
            let root = crate::overlay::root(col().w_full().h_full()).child(field);
            if !s.select.is_open() {
                return root;
            }
            let mut panel = col().w(160.);
            for (at, entry) in s.items().into_iter().enumerate() {
                panel = panel.child(item(
                    row().size(160., 30.),
                    "pick",
                    at,
                    entry,
                    Dynamic::handle,
                ));
            }
            root.child(popup(panel, "pick", Mode::Single, 0.))
        },
    )
}

#[test]
fn release_cannot_press_a_replacement_option() {
    let mut rt = dynamic();
    click(&mut rt, "pick");
    let (x, y) = rt.find("pick-option-0").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.);
    rt.update(|s, tx| s.replace(vec![3, 2], tx));
    rt.frame(0.);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert_eq!(rt.state.chosen, None);
    assert!(rt.state.select.is_open());
    click(&mut rt, "pick-option-0");
    assert_eq!(rt.state.chosen, Some(3));
}

#[test]
fn keyboard_selection_follows_keys_across_reorders_with_equal_labels() {
    let mut rt = dynamic();
    key(&mut rt, RuneKey::Tab);
    key(&mut rt, RuneKey::Down);
    assert_active(&rt, "pick-option-0");
    rt.update(|s, tx| s.replace(vec![2, 1], tx));
    rt.frame(0.);
    assert_active(&rt, "pick-option-1");
    key(&mut rt, RuneKey::Enter);
    assert_eq!(rt.state.chosen, Some(1));
}

#[test]
fn releasing_a_touch_cannot_choose_a_replacement_option() {
    let mut rt = dynamic();
    click(&mut rt, "pick");
    let (x, y) = rt.find("pick-option-0").unwrap();
    rt.touch(1, rune::TouchPhase::Started, x, y, 0.);
    rt.frame(0.);
    rt.update(|s, tx| s.replace(vec![3, 2], tx));
    rt.frame(0.);
    rt.touch(1, rune::TouchPhase::Ended, x, y, 0.05);
    rt.frame(0.05);
    assert_eq!(rt.state.chosen, None);
    assert!(rt.state.select.is_open());
    rt.touch(2, rune::TouchPhase::Started, x, y, 0.1);
    rt.touch(2, rune::TouchPhase::Ended, x, y, 0.15);
    rt.frame(0.1);
    assert_eq!(rt.state.chosen, Some(3));
}

#[test]
fn keeping_the_pressed_option_in_place_preserves_its_click() {
    let mut rt = dynamic();
    click(&mut rt, "pick");
    let (x, y) = rt.find("pick-option-0").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.);
    rt.update(|s, tx| s.replace(vec![1, 3], tx));
    rt.frame(0.);
    rt.pointer_up(x, y);
    rt.frame(0.);
    assert_eq!(rt.state.chosen, Some(1));
}

#[test]
fn trigger_preserves_host_focus_and_shortcuts_without_losing_navigation() {
    let mut rt = runtime(State::default(), |s, _| {
        let field = row()
            .label("Fruit")
            .size(160., 30.)
            .on_focus_change(|s: &mut State, focused, _| s.focused = focused)
            .on_key(|s: &mut State, event, _| {
                if event.key != RuneKey::Function(2) {
                    return false;
                }
                s.shortcut = true;
                true
            });
        trigger(field, "fruit", &s.select, |s: &mut State, input, tx| {
            s.handle(input, tx);
        })
    });
    key(&mut rt, RuneKey::Tab);
    assert!(rt.state.focused);
    key(&mut rt, RuneKey::Function(2));
    assert!(rt.state.shortcut);
    key(&mut rt, RuneKey::Down);
    assert!(rt.state.select.is_open());
}
