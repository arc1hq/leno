use super::*;
use rune::{Key, Runtime};

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..6 {
        rt.frame(0.08);
    }
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
    rt.pointer_move(x, y);
    rt.frame(0.);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    settle(rt);
}

fn fits(rt: &Runtime<State>, key: &str) {
    let [x, y, w, h] = rt
        .presented(key)
        .unwrap_or_else(|| panic!("Missing {key}"))
        .0;
    assert!(
        w > 0. && h > 0. && x >= 0. && y >= 0. && x + w <= 264. && y + h <= 288.,
        "{key}: {x}, {y}, {w}, {h}"
    );
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn select_preserves_trigger_focus() {
    let mut rt = crate::runtime_at_width("select", 264.);
    click(&mut rt, "role");
    fits(&rt, "role-list");
    click(&mut rt, "role-option-2");
    assert_eq!(rt.state.selected, "Admin");
    assert_eq!(rt.presented_focus_key(), Some("role"));
}

#[test]
fn keyboard_selection_and_disabling_an_open_list() {
    let mut rt = crate::runtime_at_width("select", 264.);
    click(&mut rt, "role");
    press(&mut rt, Key::End);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.selected, "Admin");
    click(&mut rt, "role");
    assert!(rt.state.role.is_open());
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, true, 0, tx));
    settle(&mut rt);
    assert!(!rt.state.role.is_open());
    assert!(rt.find("role-list").is_none());
    assert_eq!(rt.state.selected, "Admin");
}
