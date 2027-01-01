use super::{Lists, Moved, Transfer, transfer_message};
use crate::Ms;
use crate::behavior::reorder::{Key, KeyEvent, Phase, Reason, Source};

fn board() -> Lists<u8, &'static str> {
    vec![
        ("todo", vec![1, 2, 3]),
        ("doing", vec![4, 5]),
        ("done", vec![]),
    ]
}

#[test]
fn cross_list_group_reports_all_sources_and_the_picked_cards_position() {
    let mut moves = Transfer::new(board());
    moves.options.group = vec![5, 1];
    let grab = moves.keydown(&5, Key::Space, Ms(0));
    assert_eq!(
        transfer_message(&grab.message.unwrap(), "Five", "Doing"),
        "Picked up 2 items, Doing, position 3 of 3."
    );
    assert_eq!(moves.lists()[1].1, [4, 1, 5]);
    moves.keydown(&5, Key::Up, Ms(0));
    assert_eq!(moves.lists()[1].1, [1, 5, 4]);
    moves.keydown(&5, Key::Right, Ms(0));
    assert_eq!(moves.lists()[2].1, [1, 5]);
    assert_eq!(moves.latest(), &board());
    let drop = moves.keydown(&5, Key::Enter, Ms(1));
    assert_eq!(
        transfer_message(&drop.message.unwrap(), "Five", "Done"),
        "Dropped 2 items in Done, position 2 of 2."
    );
    let change = drop.proposal.unwrap();
    assert_eq!(change.reason, Reason::MoveKey);
    assert_eq!(
        (
            change.key,
            change.place.from,
            change.place.to,
            change.place.index
        ),
        (5, "doing", "done", 1)
    );
    assert_eq!(
        change.place.moved,
        [
            Moved {
                key: 1,
                from: "todo"
            },
            Moved {
                key: 5,
                from: "doing"
            }
        ]
    );
}

#[test]
fn constraints_filter_the_group_and_skip_unavailable_lists() {
    let mut moves = Transfer::with_accepts(board(), |key, list| {
        !matches!((*key, *list), (1, "doing") | (4, "todo"))
    });
    moves.options.group = vec![1, 2, 3, 4];
    moves.options.disabled = vec![2];
    assert!(moves.grab(&2).message.is_none());
    moves.grab(&3);
    assert_eq!(moves.draft().unwrap().keys, [1, 3]);
    assert!(moves.move_to(&"doing", 0).message.is_none());
    moves.keydown(&3, Key::Right, Ms(0));
    assert_eq!(moves.lists()[2].1, [1, 3]);
    assert!(moves.move_to(&"later", 0).message.is_some());
    assert_eq!(moves.lists()[3], ("later", vec![1, 3]));
    moves.keydown(&3, Key::Escape, Ms(0));
    assert_eq!(moves.lists(), board());
}

#[test]
fn custom_order_rtl_and_imperative_proposals_use_latest_preview() {
    let mut moves = Transfer::new(board());
    moves.options.order = Some(vec!["todo", "done", "doing"]);
    moves.grab(&2);
    moves.keydown(
        &2,
        KeyEvent {
            rtl: true,
            ..Key::Left.into()
        },
        Ms(0),
    );
    moves.release(Ms(0));
    let next = moves.move_item(&2, &"doing", 1).proposal.unwrap();
    assert_eq!(next.place.from, "done");
    assert_eq!(next.value[1].1, [4, 2, 5]);
    assert_eq!(next.reason, Reason::Imperative);
    assert!(moves.move_item(&2, &"done", 0).proposal.is_none());
}

#[test]
fn owner_changes_preserve_groups_or_end_impossible_moves() {
    let blocked = std::cell::Cell::new(false);
    let mut moves = Transfer::with_accepts(board(), |_, list| *list != "done" || !blocked.get());
    moves.options.group = vec![1, 5];
    moves.grab(&1);
    moves.move_to(&"done", 0);
    moves.sync(
        vec![
            ("todo", vec![1, 2, 3, 6]),
            ("doing", vec![5]),
            ("done", vec![7]),
        ],
        Ms(0),
    );
    assert_eq!(moves.lists()[2].1, [1, 5, 7]);
    blocked.set(true);
    moves.rebase();
    assert!(moves.draft().is_none());
    blocked.set(false);
    moves.grab(&1);
    moves.move_to(&"done", 0);
    moves.sync(vec![("todo", vec![1, 2])], Ms(0));
    assert!(moves.draft().is_none());
    moves.grab(&1);
    moves.sync(vec![("todo", vec![2])], Ms(0));
    assert!(moves.release(Ms(0)).proposal.is_none());
}

#[test]
fn nearest_column_and_virtualized_rows_count_unrendered_items() {
    let mut moves = Transfer::new(vec![(0, vec![9]), (1, vec![0, 1, 2, 3, 4, 5, 6])]);
    moves.pick_up(&9, Source::Pointer { focused: true });
    let list = |k: &i32| Some([if *k == 0 { 0.0 } else { 100.0 }, 0.0, 80.0, 120.0]);
    let item = |k: &u8| match k {
        2 => Some([100.0, 0.0, 80.0, 40.0]),
        4 => Some([100.0, 40.0, 80.0, 40.0]),
        _ => None,
    };
    moves.pointer_move([95.0, 1.0], list, item);
    assert_eq!(moves.lists()[1].1, [0, 1, 9, 2, 3, 4, 5, 6]);
    moves.pointer_move([140.0, 35.0], list, item);
    assert_eq!(moves.lists()[1].1, [0, 1, 2, 9, 3, 4, 5, 6]);
    moves.pointer_move([140.0, 90.0], list, item);
    assert_eq!(moves.lists()[1].1, [0, 1, 2, 3, 4, 9, 5, 6]);
    let out = moves.pointer_end(false, Ms(0));
    assert!(out.refocus);
    assert_eq!(out.proposal.unwrap().reason, Reason::Drag);
}

#[test]
fn cancelled_pointer_transfer_restores_the_entire_group() {
    let mut moves = Transfer::new(board());
    moves.options.group = vec![1, 4];
    moves.pick_up(&1, Source::Pointer { focused: false });
    moves.move_to(&"done", 0);
    assert!(moves.dragging(&4));
    let out = moves.pointer_end(true, Ms(0));
    assert!(!out.refocus);
    assert_eq!(out.message.unwrap().phase, Phase::Cancel);
    assert_eq!(moves.lists(), board());
}

#[test]
fn a_full_list_takes_its_own_items_back() {
    // The host counts what it has saved, where the item never left.
    let mut moves = Transfer::with_accepts(board(), |_, list| *list != "doing");
    moves.pick_up(&4, Source::Pointer { focused: false });
    moves.move_to(&"done", 0);
    assert!(moves.takes(&"doing"));
    moves.move_to(&"doing", 1);
    assert_eq!(moves.lists()[1].1, [5, 4]);
    moves.cancel();
    moves.keydown(&4, Key::Space, Ms(0));
    moves.keydown(&4, Key::Right, Ms(0));
    moves.keydown(&4, Key::Left, Ms(0));
    assert_eq!(moves.lists(), board());
    moves.cancel();
    // Only what is held may return, and only home.
    moves.grab(&1);
    assert!(!moves.takes(&"doing"));
    assert!(moves.move_to(&"doing", 0).message.is_none());
    moves.cancel();
    let gone = vec![("todo", vec![4]), ("doing", vec![])];
    moves.sync(gone, Ms(0));
    assert!(moves.move_item(&4, &"doing", 0).proposal.is_none());
}

#[test]
fn a_group_member_that_is_disabled_during_a_move_stays_behind() {
    let mut moves = Transfer::new(board());
    moves.options.group = vec![1, 2, 3];
    moves.grab(&1);
    moves.move_to(&"done", 0);
    moves.options.disabled = vec![2];
    moves.rebase();
    assert_eq!(moves.draft().unwrap().keys, [1, 3]);
    assert_eq!(moves.lists()[0].1, [2]);
    assert_eq!(moves.lists()[2].1, [1, 3]);
    let change = moves.release(Ms(0)).proposal.unwrap();
    assert_eq!(change.value[0].1, [2]);
}
