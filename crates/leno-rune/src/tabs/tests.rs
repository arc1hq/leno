use super::*;
use rune::{Cx, Env, Key, KeyEvent, Runtime, col, el, row};

fn runtime<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (640.0, 480.0), Env::default());
    rt.frame(0.0);
    rt
}

fn key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

fn control(name: &str) -> El {
    el().label(name).key(name).size(80.0, 28.0)
}

struct State {
    selected: String,
    activation: Activation,
    orientation: Orientation,
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let mut tabs = Tabs::new(
        [
            Tab::new("one"),
            Tab::new("two").disabled(true),
            Tab::new("three"),
        ],
        Some(&state.selected),
    );
    tabs.activation = state.activation;
    tabs.orientation = state.orientation;
    let mut bar = list(row(), &tabs);
    for (at, label) in ["one", "two", "three"].iter().enumerate() {
        bar = bar.child(tab(control(label), &tabs, at, |s: &mut State, next, _| {
            s.selected = next.to_owned();
        }));
    }
    root(
        col()
            .child(bar)
            .child(panel(el().size(240.0, 64.0), tabs.selected().unwrap())),
    )
}

#[test]
fn automatic_tabs_wrap_but_only_activate_enabled_targets() {
    let mut rt = runtime(
        State {
            selected: "three".into(),
            activation: Activation::Automatic,
            orientation: Orientation::Horizontal,
        },
        view,
    );
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("three"));
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.selected, "one");
    assert!(rt.find_by_role("tabpanel", "one").is_ok());
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("two"));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.selected, "one");
    key(&mut rt, Key::End);
    assert_eq!(rt.state.selected, "three");
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("three-panel"));
}

#[test]
fn vertical_manual_tabs_wait_for_space_or_click() {
    let mut rt = runtime(
        State {
            selected: "one".into(),
            activation: Activation::Manual,
            orientation: Orientation::Vertical,
        },
        view,
    );
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("one"));
    key(&mut rt, Key::Up);
    assert_eq!(rt.presented_focus_key(), Some("three"));
    assert_eq!(rt.state.selected, "one");
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.selected, "three");
    rt.click("one");
    assert_eq!(rt.state.selected, "one");
}

#[test]
fn tab_leaves_a_manually_focused_tab_and_returns_to_the_selected_one() {
    let mut rt = runtime(
        State {
            selected: "three".into(),
            activation: Activation::Manual,
            orientation: Orientation::Horizontal,
        },
        view,
    );
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Home);
    assert_eq!(rt.presented_focus_key(), Some("one"));
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("three-panel"));
    let mut back = KeyEvent::from(Key::Tab);
    back.mods.shift = true;
    rt.key(back);
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("three"));
}

#[test]
fn rtl_navigation_obeys_non_looping_edges() {
    let mut rt = runtime(String::from("one"), |selected: &String, _| {
        let mut tabs = Tabs::new(["one", "two"].map(Tab::new), Some(selected));
        tabs.looping = false;
        let mut bar = list(row().dir(rune::Direction::Rtl), &tabs);
        for (at, label) in ["one", "two"].iter().enumerate() {
            bar = bar.child(tab(control(label), &tabs, at, |s: &mut String, next, _| {
                next.clone_into(s);
            }));
        }
        bar
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some("one"));
    key(&mut rt, Key::Left);
    assert_eq!(rt.state, "two");
    key(&mut rt, Key::Left);
    assert_eq!(rt.presented_focus_key(), Some("two"));
}

#[test]
fn tab_list_preserves_host_shortcuts() {
    let mut rt = runtime(false, |_, _| {
        let tabs = Tabs::new([Tab::new("one")], None);
        let bar = row().on_key(|handled: &mut bool, event, _| {
            if event.key != Key::Escape {
                return false;
            }
            *handled = true;
            true
        });
        list(bar, &tabs).child(tab(control("one"), &tabs, 0, |_: &mut bool, _, _| {}))
    });
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("one"));
    key(&mut rt, Key::Escape);
    assert!(rt.state);
}
