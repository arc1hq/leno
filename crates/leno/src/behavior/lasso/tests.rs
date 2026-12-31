use super::*;

const ITEMS: [(char, Rect); 3] = [
    ('a', [15.0, 30.0, 5.0, 5.0]),
    ('b', [25.0, 30.0, 5.0, 5.0]),
    ('c', [35.0, 30.0, 5.0, 5.0]),
];

fn drag(at: Point) -> Input {
    Input::Move { pointer: 1, at }
}

#[test]
fn reverse_drag_is_local_and_shift_unions_without_duplicates() {
    let mut lasso = Lasso::default();
    lasso.begin(1, [10.0, 20.0], [35.0, 40.0], ITEMS, &['b', 'z'], true);
    assert_eq!(lasso.on(drag([12.0, 25.0])), Effect::Capture(1));
    assert_eq!(lasso.draft().unwrap().rect, [2.0, 5.0, 23.0, 15.0]);
    assert!(lasso.touches(&'a'));
    assert!(!lasso.touches(&'c'));
    assert_eq!(lasso.on(Input::Up(1)), Effect::Select(vec!['b', 'z', 'a']));
    assert!(lasso.draft().is_none());
    assert_eq!(lasso.on(Input::Up(1)), Effect::Pass);
}

#[test]
fn threshold_leaves_clicks_alone_and_ignores_extra_fingers() {
    let mut lasso = Lasso::default();
    let begin = |lasso: &mut Lasso<char>, pointer| {
        lasso.begin(pointer, [0.0; 2], [10.0; 2], ITEMS, &[], false)
    };
    assert!(begin(&mut lasso, 1));
    assert_eq!(lasso.on(drag([12.0; 2])), Effect::Pass);
    assert!(lasso.draft().is_none());
    assert_eq!(lasso.on(Input::Up(1)), Effect::Click);
    assert!(begin(&mut lasso, 1));
    assert_eq!(lasso.on(drag([10.0, 13.0])), Effect::Capture(1));
    assert!(!begin(&mut lasso, 2));
    assert_eq!(lasso.on(Input::Cancel(2)), Effect::Pass);
    assert_eq!(lasso.on(Input::Up(2)), Effect::Pass);
    assert_eq!(lasso.on(drag([50.0; 2])), Effect::Drawing);
    assert_eq!(lasso.on(Input::Escape), Effect::Cancelled);
    assert_eq!(lasso.on(Input::Up(1)), Effect::Pass);
}

#[test]
fn each_move_recomputes_from_the_original_selectable_snapshot() {
    let mut lasso = Lasso::default();
    let selectable = ITEMS.into_iter().filter(|(k, _)| *k != 'b');
    lasso.begin(1, [0.0; 2], [0.0; 2], selectable, &['z'], false);
    lasso.on(drag([45.0; 2]));
    assert_eq!(lasso.draft().unwrap().keys, ['a', 'c']);
    lasso.on(drag([30.0, 40.0]));
    assert_eq!(lasso.on(Input::Up(1)), Effect::Select(vec!['a']));
    lasso.begin(1, [0.0; 2], [0.0; 2], ITEMS, &['z'], false);
    lasso.on(drag([10.0; 2]));
    assert_eq!(lasso.on(Input::Up(1)), Effect::Select(vec![]));
}

#[test]
fn veto_discards_the_draft_without_signalling_a_new_selection() {
    let mut lasso = Lasso::default();
    lasso.begin(1, [0.0; 2], [0.0; 2], ITEMS, &[], false);
    lasso.on(drag([45.0; 2]));
    assert_eq!(
        lasso.on_if(Input::Up(1), |keys| keys.len() <= 2),
        Effect::Rejected
    );
    assert!(lasso.draft().is_none());
}
