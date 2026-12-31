use super::{
    DepthRange, Place, Row, TreeReorder, depth_range, moved_rows, place_of, subtree_end,
    tree_reorder_message,
};
use crate::Ms;
use crate::behavior::reorder::{Handling, Key, KeyEvent, Reason, Source};

fn rows(items: &[(u8, usize)]) -> Vec<Row<u8>> {
    items
        .iter()
        .map(|&(key, depth)| Row::new(key, depth))
        .collect()
}

fn notes() -> Vec<Row<u8>> {
    rows(&[(1, 0), (2, 0), (3, 1), (4, 2), (5, 1), (6, 0)])
}

#[test]
fn reads_subtree_and_sibling_positions_and_rejects_invalid_anchors() {
    let data = notes();
    assert_eq!(subtree_end(&data, 1), 5);
    assert_eq!(place_of(&data, 4), Some((Some(1), 1)));
    assert_eq!(place_of(&data, 5), Some((None, 2)));
    assert_eq!(place_of(&data, 6), None);
    assert_eq!(
        depth_range(Some(&data[2]), Some(&data[3]), None),
        DepthRange { min: 2, max: 2 }
    );
    assert_eq!(
        depth_range(Some(&data[2]), Some(&data[3]), Some(1)),
        DepthRange { min: 2, max: 1 }
    );
    assert_eq!(moved_rows(&data, &3, Some(&4), 0), data);
    assert_eq!(
        moved_rows(&data, &3, Some(&1), 0),
        rows(&[(3, 0), (4, 1), (1, 0), (2, 0), (5, 1), (6, 0)])
    );
}

#[test]
fn keyboard_moves_subtrees_and_announces_position_under_parent() {
    let mut tree = TreeReorder::new(notes());
    tree.keydown(&3, Key::Space, Ms(0));
    assert!(tree.moving(&4));
    assert_eq!(tree.keydown(&3, Key::Other, Ms(0)).handling, Handling::Stop);
    let out = tree.keydown(&3, Key::Down, Ms(0));
    assert_eq!(out.handling, Handling::PreventAndStop);
    assert_eq!(
        tree.rows(),
        rows(&[(1, 0), (2, 0), (5, 1), (3, 1), (4, 2), (6, 0)])
    );
    let drop = tree.keydown(&3, Key::Space, Ms(0));
    assert_eq!(
        tree_reorder_message(&drop.message.unwrap(), "Site", Some("Projects")),
        "Dropped Site at level 2 in Projects, position 2 of 2."
    );
    let proposal = drop.proposal.unwrap();
    assert_eq!(
        proposal.place,
        Place {
            parent: Some(2),
            index: 1,
            total: 2,
            level: 2
        }
    );
    assert_eq!(proposal.reason, Reason::MoveKey);
    assert!(!tree.moving(&4));
    tree.sync(proposal.value, Ms(1));
    assert_eq!(tree.wake_at(), None);
}

#[test]
fn moving_through_a_deeper_branch_preserves_the_keyboard_aim() {
    let mut tree = TreeReorder::new(notes());
    tree.grab(&1);
    for (at, depth) in [1, 2, 1, 0, 0].into_iter().enumerate() {
        tree.keydown(&1, Key::Down, Ms(0));
        assert_eq!(tree.rows()[at + 1], Row::new(1, depth));
        if at == 1 {
            assert!(tree.keydown(&1, Key::Left, Ms(0)).message.is_none());
        }
    }
    tree.keydown(&1, Key::Home, Ms(0));
    assert!(tree.release(Ms(0)).proposal.is_none());
}

#[test]
fn collapsed_branches_skip_descendants_and_rtl_indents_at_the_end() {
    let mut tree = TreeReorder::new(notes());
    tree.options.visible = Some(vec![1, 2, 6]);
    tree.grab(&1);
    tree.keydown(&1, Key::Down, Ms(0));
    tree.keydown(
        &1,
        KeyEvent {
            rtl: true,
            ..Key::Left.into()
        },
        Ms(0),
    );
    assert_eq!(
        tree.rows(),
        rows(&[(2, 0), (3, 1), (4, 2), (5, 1), (1, 1), (6, 0)])
    );
    tree.cancel();
    assert_eq!(tree.rows(), notes());
}

#[test]
fn depth_limit_accounts_for_children_and_skips_impossible_slots() {
    let mut tree = TreeReorder::new(rows(&[
        (1, 0),
        (2, 1),
        (3, 2),
        (4, 1),
        (5, 0),
        (6, 1),
        (7, 2),
    ]));
    tree.options.max_depth = Some(2);
    tree.grab(&5);
    tree.keydown(&5, Key::Up, Ms(0));
    assert_eq!(
        tree.rows(),
        rows(&[(5, 0), (6, 1), (7, 2), (1, 0), (2, 1), (3, 2), (4, 1)])
    );
    tree.cancel();
    assert!(tree.move_item(&5, Some(&2), 1).proposal.is_none());
    let mut tree = TreeReorder::new(notes());
    tree.options.max_depth = Some(2);
    let proposal = tree.move_item(&3, Some(&6), 3).proposal.unwrap();
    assert_eq!(proposal.place.parent, Some(2));
    assert_eq!(proposal.value[4], Row::new(4, 2));
}

#[test]
fn pointer_uses_visible_middles_and_rounds_half_indents_toward_positive() {
    let mut tree = TreeReorder::new(notes());
    tree.pick_up(&6, Source::Pointer { focused: false });
    let rect = |k: &u8| Some([0.0, f32::from(*k - 1) * 20.0, 200.0, 20.0]);
    tree.pointer_move([0.0, 110.0], [36.0, 85.0], false, rect);
    assert_eq!(tree.rows()[4], Row::new(6, 2));
    tree.pointer_move([0.0, 110.0], [24.0, 85.0], false, rect);
    let change = tree.pointer_end(false, Ms(0)).proposal.unwrap();
    assert_eq!(change.place.parent, Some(2));
    assert_eq!(change.place.index, 1);
    assert_eq!(change.reason, Reason::Drag);
    tree.pick_up(&6, Source::Pointer { focused: false });
    tree.pointer_move([0.0, 90.0], [12.0, 150.0], true, rect);
    assert_eq!(tree.rows()[5], Row::new(6, 1));
    tree.pointer_end(true, Ms(2));
    assert_eq!(tree.rows(), change.value);
}

#[test]
fn rebase_follows_parent_and_siblings_and_refreshes_descendants() {
    let mut tree = TreeReorder::new(notes());
    tree.grab(&3);
    tree.keydown(&3, Key::Down, Ms(0));
    tree.sync(
        rows(&[(2, 0), (3, 1), (7, 2), (5, 1), (1, 0), (6, 0)]),
        Ms(1),
    );
    assert_eq!(
        tree.rows(),
        rows(&[(2, 0), (5, 1), (3, 1), (7, 2), (1, 0), (6, 0)])
    );
    assert!(tree.moving(&7));
    assert!(!tree.moving(&4));
    tree.sync(rows(&[(2, 0), (3, 1), (7, 2), (1, 0), (6, 0)]), Ms(2));
    assert_eq!(tree.rows()[1], Row::new(3, 1));
    tree.sync(rows(&[(2, 0), (1, 0), (6, 0)]), Ms(3));
    assert!(tree.draft().is_none());
    assert!(tree.release(Ms(4)).proposal.is_none());
}

#[test]
fn rebase_falls_back_to_next_sibling_or_next_surviving_row() {
    let mut tree = TreeReorder::new(rows(&[(1, 0), (2, 0), (3, 0), (4, 0)]));
    tree.grab(&4);
    tree.place(2, 0);
    tree.sync(rows(&[(1, 0), (3, 0), (4, 0)]), Ms(1));
    assert_eq!(tree.rows(), rows(&[(1, 0), (4, 0), (3, 0)]));
    tree.cancel();
    tree.grab(&4);
    tree.place(1, 1);
    tree.sync(rows(&[(3, 0), (4, 0)]), Ms(2));
    assert_eq!(tree.rows(), rows(&[(4, 0), (3, 0)]));
}
