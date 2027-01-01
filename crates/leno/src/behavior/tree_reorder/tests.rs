use super::{
    DepthRange, Moved, Place, Rest, Row, Target, TreeReorder, depth_range, moved_items, moved_rows,
    place_of, rows_of, subtree_end, tree_reorder_message,
};
use crate::behavior::reorder::{Handling, Key, KeyEvent, Reason, Source};
use crate::behavior::tree_collection::{TreeItemData, visible_tree_rows};
use crate::{Ms, Rect};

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

fn folders() -> Vec<TreeItemData<u8>> {
    let item = |key: u8| TreeItemData::new(key, format!("Item {key}"));
    let branch = |key, children| TreeItemData {
        children: Some(children),
        ..item(key)
    };
    vec![
        branch(1, vec![item(2), branch(3, vec![item(4)])]),
        branch(5, vec![]),
        item(6),
    ]
}

fn rect(key: u8) -> Rect {
    [0.0, f32::from(key) * 20.0, 100.0, 20.0]
}

fn outline(open: &[u8]) -> TreeReorder<u8> {
    let items = folders();
    let mut tree = TreeReorder::new(Vec::new());
    tree.reflect(&items, &visible_tree_rows(&items, open));
    tree
}

#[test]
fn only_branches_hold_others_and_their_middle_takes_a_drop() {
    let mut tree = outline(&[1]);
    assert_eq!(tree.rows(), rows_of(&folders()));
    tree.pointer_start(&6, false);
    assert_eq!(tree.target(), None, "it is where it started");
    let mut drag = |y| {
        tree.pointer_move([0.0, 130.0], [0.0, y], false, |key| Some(rect(*key)));
        (
            tree.target(),
            tree.over([0.0, y], |key| Some(rect(*key))).copied(),
        )
    };
    assert_eq!(drag(110.0), (Some(Target::Into(5)), Some(5)));
    assert_eq!(drag(101.0), (Some(Target::After(3, 1)), None));
    assert_eq!(drag(70.0), (Some(Target::Into(3)), Some(3)));
    assert_eq!(drag(30.0), (Some(Target::After(1, 2)), Some(1)));
    assert_eq!(drag(21.0), (Some(Target::Before(1, 1)), None));
    assert_eq!(drag(52.0), (Some(Target::After(2, 2)), None));
    tree.keydown(&6, Key::Escape, Ms(0));
    tree.cancel();
    tree.grab(&6);
    tree.keydown(&6, Key::Right, Ms(0));
    assert_eq!(tree.target(), Some(Target::Into(5)));
    tree.cancel();
    let mut leaf = TreeReorder::new(rows(&[(1, 0), (2, 0)]));
    leaf.options.branches = Some(vec![]);
    leaf.grab(&2);
    leaf.keydown(&2, Key::Right, Ms(0));
    assert_eq!(leaf.proposal(), None, "a leaf holds nothing");
}

#[test]
fn a_drop_into_a_closed_branch_goes_last_and_gives_the_app_its_items() {
    let mut tree = outline(&[]);
    tree.grab(&6);
    tree.keydown(&6, Key::Home, Ms(0));
    tree.keydown(&6, Key::Down, Ms(0));
    tree.keydown(&6, Key::Right, Ms(0));
    let change = tree.release(Ms(0)).proposal.unwrap();
    let moved = Moved::new(&folders(), &change);
    assert_eq!((moved.parent, moved.index), (Some(1), 2));
    let first = moved.items[0].children.as_ref().unwrap();
    assert_eq!(first.iter().map(|i| i.value).collect::<Vec<_>>(), [2, 3, 6]);
    assert_eq!(moved.items[1].children, Some(Vec::new()), "still a branch");
    assert_eq!(moved_items(&folders(), &rows_of(&folders())), folders());
    let out = rows(&[(1, 0), (2, 1), (3, 1), (5, 0), (4, 1), (6, 0)]);
    let items = moved_items(&folders(), &out);
    assert_eq!(rows_of(&items), out);
    assert_eq!(
        items[0].children.as_ref().unwrap()[1].children,
        Some(vec![])
    );
}

#[test]
fn a_rest_on_one_branch_opens_it_once() {
    let mut rest = Rest::default();
    rest.over(Some(&1), Ms(0));
    rest.over(Some(&1), Ms(500));
    assert_eq!(rest.take(Ms(599)), None);
    rest.over(Some(&2), Ms(599));
    assert_eq!(rest.take(Ms(700)), None, "another branch starts over");
    assert_eq!(rest.wake_at(), Some(Ms(1199)));
    assert_eq!(rest.take(Ms(1199)), Some(2));
    assert_eq!(rest.take(Ms(2000)), None);
    rest.over(None, Ms(2000));
    assert_eq!(rest.wake_at(), None);
}
