use super::*;
fn start() -> Input<u8> {
    Input::Down {
        key: 1,
        boxes: vec![(1, [0.0, 0.0, 8.0, 8.0]), (2, [9.0, 0.0, 8.0, 8.0])],
    }
}
#[test]
fn a_slide_uses_the_landing_position_and_can_be_canceled() {
    let mut p = Preview::default();
    p.on(start(), None, |_| true);
    assert!(p.dragging());
    assert_eq!(p.current(), Some(&1));
    assert_eq!(
        p.on(Input::Up([10.0, 1.0]), None, |_| true),
        [Effect::Choose(2), Effect::Preview(None, Reason::Press)]
    );
    p.on(start(), None, |_| true);
    p.on(Input::Move([10.0, 1.0]), None, |_| true);
    assert_eq!(p.current(), Some(&2));
    assert_eq!(
        p.on(Input::Cancel, None, |_| true),
        [Effect::Preview(None, Reason::FocusOut)]
    );
    assert_eq!(p.on(Input::Up([1.0, 1.0]), None, |_| true), []);
}

#[test]
fn keyboard_ignores_selected_and_disabled_items_and_allows_a_veto() {
    let mut p = Preview::default();
    let enabled = |k: &u8| *k != 3;
    for k in [1, 3] {
        assert_eq!(p.on(Input::Navigate(k), Some(&1), enabled), []);
    }
    assert_eq!(
        p.on(Input::Navigate(2), Some(&1), enabled),
        [
            Effect::Preview(Some(2), Reason::Navigation),
            Effect::Announce(2)
        ]
    );
    assert_eq!(
        p.on_checked(Input::Activate(1), Some(&1), enabled, |e| !matches!(
            e,
            Effect::Choose(_)
        )),
        [Effect::Preview(None, Reason::Press)]
    );
    assert_eq!(p.current(), None);
    p.on(Input::Navigate(2), None, enabled);
    assert_eq!(
        p.on(Input::Escape, None, enabled),
        [Effect::Preview(None, Reason::Escape)]
    );
}

#[test]
fn release_on_a_disabled_item_clears_the_last_hover_without_choosing() {
    let mut p = Preview::default();
    let enabled = |k: &u8| *k != 2;
    p.on(start(), None, enabled);
    assert_eq!(
        p.on(Input::Up([10.0, 1.0]), None, enabled),
        [Effect::Preview(None, Reason::FocusOut)]
    );
    assert_eq!(p.current(), None);
    assert!(!p.dragging());
}
