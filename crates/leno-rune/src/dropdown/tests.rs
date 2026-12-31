use super::*;
use rune::{Cx, Env, Key, Runtime, text};

struct App {
    menu: Dropdown,
    chosen: Vec<Vec<usize>>,
    context: bool,
}

fn state(context: bool) -> App {
    App {
        menu: Dropdown::new(
            "options",
            vec![
                Row::label("File"),
                Row::item("Print").enabled(false),
                Row::submenu("Export", vec![Row::item("PDF"), Row::item("Text")]),
                Row::separator(),
                Row::checkbox("Wrap", false),
                Row::radio("Blue", false),
                Row::radio("Red", false),
                Row::item("Save"),
            ],
        ),
        chosen: vec![],
        context,
    }
}

fn view(app: &App, _: &mut Cx<App>) -> El {
    fn get(s: &mut App) -> &mut Dropdown {
        &mut s.menu
    }
    let trigger = text("Options").size(140., 32.);
    let panel = |_: usize| col().w(140.);
    let item = |row: &Row, _: bool| text(row.label.clone()).size(140., 24.);
    let send = |s: &mut App, path: &[usize], _: &mut Tx| s.chosen.push(path.to_vec());
    let menu = if app.context {
        app.menu.context(trigger, panel, item, get, send)
    } else {
        app.menu.view(trigger, panel, item, get, send)
    };
    crate::overlay::root(
        col()
            .w_full()
            .h_full()
            .padding(30.)
            .child(menu)
            .child(text("Next").key("next").focusable(true)),
    )
}

fn runtime(context: bool) -> Runtime<App> {
    let mut rt = Runtime::new(state(context), view, (620., 440.), Env::default());
    rt.frame(0.);
    rt
}

fn key(rt: &mut Runtime<App>, k: Key) {
    rt.key(k.into());
    rt.frame(0.);
}

fn click(rt: &mut Runtime<App>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
}

#[test]
fn keyboard_opens_nested_menu_and_returns_focus_one_level_at_a_time() {
    let mut rt = runtime(false);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Right);
    assert!(rt.find("options:panel:1").is_some());
    key(&mut rt, Key::Escape);
    assert!(rt.find("options:panel:1").is_none());
    assert!(rt.state.menu.is_open());
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen, [vec![2, 1]]);
    assert!(!rt.state.menu.is_open());
    key(&mut rt, Key::Up);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen, [vec![2, 1], vec![7]]);
}

#[test]
fn pointer_toggles_items_and_outside_press_dismisses() {
    let mut rt = runtime(false);
    click(&mut rt, "options");
    for i in [1, 4, 5, 6] {
        click(&mut rt, &format!("options:item:0:{i}"));
    }
    assert_eq!(rt.state.chosen, [vec![4], vec![5], vec![6]]);
    let rows = rt.state.menu.rows();
    assert!(rows[4].checked && !rows[5].checked && rows[6].checked);
    rt.pointer_down(5., 5.);
    rt.pointer_up(5., 5.);
    rt.frame(0.);
    assert!(!rt.state.menu.is_open());
}

#[test]
fn hover_rests_before_opening_child_and_pointer_can_choose_inside_it() {
    let mut rt = runtime(false);
    click(&mut rt, "options");
    let (x, y) = rt.find("options:item:0:2").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.02);
    assert!(rt.find("options:panel:1").is_none());
    rt.frame(0.14);
    rt.frame(0.01);
    assert!(rt.find("options:panel:1").is_some());
    click(&mut rt, "options:item:1:0");
    assert_eq!(rt.state.chosen, [vec![2, 0]]);
}

#[test]
fn context_menu_opens_on_secondary_release_and_tab_dismisses() {
    let mut rt = runtime(true);
    let (x, y) = rt.find("options").unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.);
    assert_eq!(
        rt.state.menu.menu().origin(),
        Some(&leno::pattern::menu::Origin::Point([x, y]))
    );
    key(&mut rt, Key::Tab);
    assert!(!rt.state.menu.is_open());
    assert_eq!(rt.state.menu.menu().reason(), Reason::FocusOut);
}

#[test]
fn rtl_reverses_submenu_arrows_and_typeahead_commits_an_action() {
    let mut rt = runtime(false);
    rt.update(|s, _| s.menu = s.menu.clone().rtl(true));
    rt.frame(0.);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Left);
    assert!(rt.find("options:panel:1").is_some());
    key(&mut rt, Key::Right);
    assert!(rt.find("options:panel:1").is_none());
    key(&mut rt, Key::Text("s".into()));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen, [vec![7]]);
}

#[test]
fn leaving_before_hover_deadline_cancels_the_pending_submenu() {
    let mut rt = runtime(false);
    click(&mut rt, "options");
    let (x, y) = rt.find("options:item:0:2").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.02);
    let (x, y) = rt.find("options:item:0:4").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.2);
    rt.frame(0.02);
    assert!(rt.find("options:panel:1").is_none());
    assert_eq!(
        rt.state.menu.menu().highlight(0, rt.state.menu.rows()),
        Some(4)
    );
}

#[test]
fn keyboard_context_menu_opens_below_the_target() {
    let mut rt = runtime(true);
    key(&mut rt, Key::Tab);
    let [x, y, _, h] = rt.presented("options").unwrap().0;
    for shortcut in [Key::ContextMenu, Key::Function(10)] {
        let mut event = KeyEvent::from(shortcut);
        event.mods.shift = event.key == Key::Function(10);
        rt.key(event);
        rt.frame(0.);
        assert!(rt.state.menu.is_open());
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
        let [left, top, ..] = rt.presented("options:panel:0").unwrap().0;
        assert!((left - x).abs() < 1. && (top - y - h).abs() < 1.);
        key(&mut rt, Key::Escape);
    }
}

fn repeat(rt: &mut Runtime<App>, k: Key, code: rune::PhysicalKeyCode) {
    rt.physical_key_input(
        rune::PhysicalInput::Key {
            key: code,
            mods: rune::Mods::default(),
            pressed: true,
            repeat: true,
            text: None,
            consumed_mods: rune::Mods::default(),
        },
        k.into(),
        None,
    );
    rt.frame(0.);
}

#[test]
fn holding_enter_after_a_choice_does_not_reopen_the_menu() {
    let mut rt = runtime(false);
    for k in [Key::Tab, Key::Up, Key::Enter] {
        key(&mut rt, k);
    }
    assert_eq!(rt.state.chosen, [vec![7]]);
    assert_eq!(rt.presented_focus_key(), Some("options"));
    repeat(&mut rt, Key::Enter, rune::PhysicalKeyCode::Enter);
    assert!(!rt.state.menu.is_open());
}

#[test]
fn holding_escape_after_closing_a_child_does_not_dismiss_its_parent() {
    let mut rt = runtime(false);
    for k in [Key::Tab, Key::Down, Key::Right, Key::Escape] {
        key(&mut rt, k);
    }
    repeat(&mut rt, Key::Escape, rune::PhysicalKeyCode::Escape);
    assert!(rt.state.menu.is_open());
    assert_eq!(rt.presented_focus_key(), Some("options:panel:0"));
    key(&mut rt, Key::Escape);
    assert_eq!(rt.presented_focus_key(), Some("options"));
}

#[test]
fn controlled_checks_are_proposals_until_accepted() {
    let mut rt = runtime(false);
    rt.update(|s, _| s.menu = s.menu.clone().controlled(true));
    click(&mut rt, "options");
    click(&mut rt, "options:item:0:4");
    assert_eq!(rt.state.chosen, [vec![4]]);
    assert!(!rt.state.menu.rows()[4].checked);
    assert!(rt.state.menu.is_open());
    rt.update(|s, _| assert!(s.menu.accept(&s.chosen[0])));
    assert!(rt.state.menu.rows()[4].checked);
    click(&mut rt, "options:item:0:5");
    assert!(!rt.state.menu.rows()[5].checked);
    rt.update(|s, _| assert!(s.menu.accept(&s.chosen[1])));
    click(&mut rt, "options:item:0:6");
    assert!(rt.state.menu.rows()[5].checked);
    assert!(!rt.state.menu.rows()[6].checked);
    rt.update(|s, _| assert!(s.menu.accept(&s.chosen[2])));
    assert!(!rt.state.menu.rows()[5].checked && rt.state.menu.rows()[6].checked);
}

#[test]
fn accepting_a_path_checks_every_ancestor_and_respects_group_boundaries() {
    let mut menu = Dropdown::new(
        "format",
        vec![Row::submenu(
            "Choices",
            vec![
                Row::radio("One", true),
                Row::separator(),
                Row::radio("Two", false),
                Row::radio("Three", true),
                Row::checkbox("Locked", false).enabled(false),
            ],
        )],
    )
    .controlled(true);
    for path in [
        &[][..],
        &[0],
        &[0, 1],
        &[0, 4],
        &[0, 9],
        &[0, 0, 0],
        &[2, 0],
    ] {
        assert!(!menu.accept(path));
    }
    assert!(menu.accept(&[0, 2]));
    let Kind::Submenu(children) = &menu.rows()[0].kind else {
        unreachable!()
    };
    assert!(children[0].checked && children[2].checked && !children[3].checked);
    menu.rows_mut()[0].enabled = false;
    assert!(!menu.accept(&[0, 3]));
}

#[test]
fn replacing_open_rows_cancels_submenu_navigation_and_restores_focus() {
    let mut rt = runtime(false);
    for k in [Key::Tab, Key::Down, Key::Right] {
        key(&mut rt, k);
    }
    rt.update(|s, tx| s.menu.replace_rows(vec![Row::item("New")], tx));
    rt.frame(0.);
    assert!(!rt.state.menu.is_open());
    assert_eq!(rt.presented_focus_key(), Some("options"));
    assert_eq!(rt.state.chosen, Vec::<Vec<usize>>::new());
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen, [vec![0]]);
}
