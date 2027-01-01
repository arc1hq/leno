use super::{
    Grip, Handling, Key, KeyEvent, Orientation, Phase, Reason, Reorder, Source, Start, columns_of,
    drop_index, grid_drop_index, moved_to, reorder_message, sort_to,
};
use crate::{Ms, Rect};

#[test]
fn leading_edges_strict_middles_and_rows() {
    assert_eq!(drop_index(&[10.0, 20.0, 30.0], 20.0, false), 1);
    assert_eq!(drop_index(&[30.0, 20.0, 10.0], 20.0, true), 1);
    let rects = [
        [0.0, 0.0, 20.0, 20.0],
        [20.0, 0.0, 20.0, 20.0],
        [0.0, 20.0, 20.0, 20.0],
    ];
    assert_eq!(grid_drop_index(&rects, [10.0, 21.0], false), 2);
    assert_eq!(grid_drop_index(&rects, [9.0, 21.0], true), 3);
    assert_eq!(columns_of(&[0.0, 0.1, 0.9, 1.0]), 3);
    assert_eq!(columns_of(&[]), 1);
    assert_eq!(moved_to(&[1, 2, 3, 4], &[3, 1], 9), [2, 4, 1, 3]);
    assert_eq!(moved_to(&[1, 2], &[9], 0), [1, 2]);
}

#[test]
fn keyboard_group_is_gathered_in_order_and_drops_once() {
    let mut moves = Reorder::new(vec![1, 2, 3, 4, 5]);
    moves.options.disabled = vec![2];
    moves.options.group = vec![3, 2, 1, 99];
    assert_eq!(
        moves.keydown(&2, Key::Space, Ms(0)).handling,
        Handling::Pass
    );
    let grab = moves.keydown(&3, Key::Space, Ms(0));
    assert!(grab.refocus);
    assert_eq!(moves.order(), [2, 1, 3, 4, 5]);
    assert_eq!(
        reorder_message(&grab.message.unwrap(), "Three"),
        "Picked up 2 items, position 3 of 5."
    );
    assert!(moves.moving(&1));
    assert!(!moves.dragging(&3));
    assert_eq!(
        moves.keydown(&3, Key::Other, Ms(0)).handling,
        Handling::Handled
    );
    assert!(moves.keydown(&3, Key::End, Ms(1)).proposal.is_none());
    assert!(moves.keydown(&3, Key::Down, Ms(1)).message.is_none());
    let drop = moves.keydown(&3, Key::Enter, Ms(5));
    assert_eq!(drop.proposal.unwrap().reason, Reason::MoveKey);
    assert_eq!(moves.order(), [2, 4, 5, 1, 3]);
    assert!(moves.draft().is_none());
    assert!(moves.release(Ms(6)).proposal.is_none());
    moves.sync(vec![2, 4, 5, 1, 3], Ms(7));
    assert_eq!(moves.wake_at(), None);
}

#[test]
fn refusal_escape_tab_and_focus_loss_discard_the_draft() {
    let mut moves = Reorder::new(vec![1, 2, 3]);
    moves.keydown(&1, Key::Enter, Ms(0));
    moves.keydown(&1, Key::End, Ms(1));
    let refused = moves.keydown_with(&1, Key::Enter, Ms(2), |p| p.value == [1, 2, 3]);
    assert_eq!(
        reorder_message(&refused.message.unwrap(), "One"),
        "Moved One back to position 1 of 3."
    );
    assert!(refused.proposal.is_none());
    assert_eq!(moves.order(), [1, 2, 3]);
    moves.keydown(&1, Key::Space, Ms(3));
    let tab = moves.keydown(&1, Key::Tab, Ms(3));
    assert!(!tab.handling.prevent_default());
    assert!(!tab.refocus);
    moves.keydown(&1, Key::Space, Ms(4));
    assert_eq!(moves.focus_left().message.unwrap().phase, Phase::Cancel);
    moves.grab(&1);
    assert!(moves.focus_left().message.is_none());
    assert_eq!(
        moves.keydown(&1, Key::Escape, Ms(4)).handling,
        Handling::PreventAndStop
    );
}

#[test]
fn grid_obeys_rtl_and_rejects_incomplete_vertical_steps() {
    let mut moves = Reorder::new(vec![1, 2, 3, 4, 5]);
    moves.options.orientation = Orientation::Grid { columns: 3 };
    moves.grab(&3);
    assert!(moves.keydown(&3, Key::Down, Ms(0)).message.is_none());
    let rtl = KeyEvent {
        rtl: true,
        ..Key::Right.into()
    };
    moves.keydown(&3, rtl, Ms(0));
    moves.keydown(&3, Key::Down, Ms(0));
    assert_eq!(moves.order(), [1, 2, 4, 5, 3]);
    moves.keydown(&3, Key::Home, Ms(0));
    assert_eq!(moves.order(), [3, 1, 2, 4, 5]);
}

#[test]
fn owner_edits_keep_only_survivors_and_adopt_group_order() {
    let mut moves = Reorder::new(vec![1, 2, 3, 4]);
    moves.options.group = vec![1, 2];
    moves.grab(&1);
    moves.move_to(1);
    moves.sync(vec![2, 1, 3, 4], Ms(1));
    assert_eq!(moves.order(), [3, 2, 1, 4]);
    moves.sync(vec![1, 3, 4, 5], Ms(2));
    assert_eq!(moves.order(), [3, 1, 4, 5]);
    moves.sync(vec![3, 4, 5], Ms(3));
    assert!(moves.release(Ms(4)).message.is_none());
    moves.grab(&3);
    moves.sync(vec![4, 3, 5], Ms(5));
    assert!(moves.release(Ms(6)).proposal.is_none());
}

#[test]
fn overlapping_controlled_saves_keep_the_latest_preview_and_new_grab() {
    let mut moves = Reorder::new(vec![1, 2, 3]);
    moves.grab(&1);
    moves.move_to(2);
    let first = moves.release(Ms(0)).proposal.unwrap();
    moves.grab(&2);
    moves.move_to(1);
    let second = moves.release(Ms(10)).proposal.unwrap();
    assert_eq!(second.value, [3, 2, 1]);
    moves.grab(&3);
    moves.sync(first.value, Ms(100));
    assert_eq!(moves.order(), [3, 2, 1]);
    assert_eq!(moves.wake_at(), Some(Ms(1100)));
    moves.wake(Ms(1100));
    assert!(moves.moving(&3));
    moves.sync(second.value, Ms(1200));
    moves.cancel();
    moves.grab(&1);
    moves.move_to(0);
    moves.release(Ms(1300));
    moves.wake(Ms(2299));
    assert_eq!(moves.order(), [1, 3, 2]);
    moves.wake(Ms(2300));
    assert_eq!(moves.order(), [3, 2, 1]);
}

#[test]
fn leading_edge_moves_before_the_pointer_and_gliding_rows_wait_for_reversal() {
    let mut moves = Reorder::new(vec![1, 2, 3]);
    let start = Start {
        at: [0.0, 2.0],
        rect: [0.0, 0.0, 40.0, 20.0],
    };
    let rect = |k: &u8| Some([0.0, if *k == 2 { 20.0 } else { 40.0 }, 40.0, 20.0]);
    moves.pick_up(&1, Source::Pointer { focused: false });
    moves.pointer_move(start, [0.0, 13.0], [0.0; 2], false, rect);
    assert_eq!(moves.order(), [2, 1, 3]);
    assert!(moves.dragging(&1));
    moves.pointer_move(start, [0.0, 14.0], [0.0; 2], false, rect);
    assert_eq!(moves.order(), [2, 1, 3]);
    moves.pointer_move(start, [0.0, 9.0], [0.0; 2], false, rect);
    assert_eq!(moves.order(), [1, 2, 3]);
    moves.pointer_move(start, [0.0, 50.0], [0.0; 2], false, rect);
    assert_eq!(
        moves.pointer_end(false, Ms(4)).proposal.unwrap().reason,
        Reason::Drag
    );
    let [x, y] = start.translation([4.0, 50.0], [0.0, 40.0]);
    assert!((x - 4.0).abs() < f32::EPSILON && (y - 8.0).abs() < f32::EPSILON);
}

#[test]
fn imperative_moves_propose_without_mutating_and_ignore_disabled() {
    let mut moves = Reorder::new(vec![1, 2]);
    moves.options.disabled = vec![1];
    assert!(moves.move_item(&9, 1).proposal.is_none());
    assert!(moves.move_item(&1, 0).proposal.is_none());
    let next = moves.move_item(&1, 10).proposal.unwrap();
    assert_eq!(next.reason, Reason::Imperative);
    assert_eq!(next.value, [2, 1]);
    assert_eq!(moves.order(), [1, 2]);
}

#[test]
fn drag_session_starts_only_after_threshold_and_escapes_without_a_drop() {
    use super::DRAG_OPTIONS;
    use crate::behavior::drag::{Drag, Effect};
    let mut moves = Reorder::new(vec![1, 2]);
    let (mut drag, _) = Drag::begin(4, [0.0; 2], DRAG_OPTIONS);
    assert!(!drag.update(4, [2.0; 2], None).contains(&Effect::Start));
    assert!(drag.update(4, [0.0, 30.0], None).contains(&Effect::Start));
    moves.pointer_start(&1, false);
    if let Some(Effect::Move(sample)) = drag.frame() {
        moves.pointer_move(
            Start {
                at: [0.0; 2],
                rect: [0.0, 0.0, 40.0, 20.0],
            },
            sample.at,
            [0.0; 2],
            false,
            |_| Some([0.0, 20.0, 40.0, 20.0]),
        );
    }
    assert_eq!(moves.order(), [2, 1]);
    assert_eq!(
        moves.keydown(&1, Key::Enter, Ms(0)).handling,
        Handling::Handled
    );
    for effect in drag.escape() {
        if let Effect::End { cancelled, .. } = effect {
            assert!(moves.pointer_end(cancelled, Ms(1)).proposal.is_none());
        }
    }
    assert_eq!(moves.order(), [1, 2]);
}

#[test]
fn grid_drag_crosses_rows_and_horizontal_rtl_flips_the_edge() {
    let mut moves = Reorder::new(vec![1, 2, 3, 4]);
    moves.options.orientation = Orientation::Grid { columns: 2 };
    moves.pointer_start(&1, false);
    let start = Start {
        at: [1.0, 1.0],
        rect: [0.0, 0.0, 40.0, 40.0],
    };
    moves.pointer_move(start, [26.0, 41.0], [0.0; 2], false, |key| match key {
        2 => Some([40.0, 0.0, 40.0, 40.0]),
        3 => Some([0.0, 40.0, 40.0, 40.0]),
        4 => Some([40.0, 40.0, 40.0, 40.0]),
        _ => None,
    });
    assert_eq!(moves.order(), [2, 3, 4, 1]);
    moves.cancel();
    moves.options.orientation = Orientation::Horizontal;
    moves.pointer_start(&1, false);
    moves.pointer_move(
        Start {
            at: [159.0, 1.0],
            rect: [120.0, 0.0, 40.0, 40.0],
        },
        [138.0, 1.0],
        [0.0; 2],
        true,
        |key| Some([40.0 * f32::from(4u8 - *key), 0.0, 40.0, 40.0]),
    );
    assert_eq!(moves.order(), [2, 1, 3, 4]);
}

#[test]
fn modified_or_prevented_keys_do_not_begin_a_move() {
    let mut moves = Reorder::new(vec![1, 2]);
    for event in [
        KeyEvent {
            modified: true,
            ..Key::Space.into()
        },
        KeyEvent {
            prevented: true,
            ..Key::Enter.into()
        },
    ] {
        assert!(!moves.keydown(&1, event, Ms(0)).handling.handled());
    }
    moves.grab(&1);
    moves.move_to(1);
    let out = moves.release_with(Ms(5), |_| false);
    assert_eq!(out.message.unwrap().phase, Phase::Cancel);
    assert_eq!(moves.order(), [1, 2]);
    assert_eq!(moves.wake_at(), None);
}

fn column(heights: &[f32], gap: f32) -> Vec<(usize, Rect)> {
    let mut y = 0.0;
    heights
        .iter()
        .enumerate()
        .map(|(key, &height)| {
            let rect = [0.0, y, 100.0, height];
            y += height + gap;
            (key, rect)
        })
        .collect()
}

#[test]
fn uneven_rows_keep_their_sizes_and_gaps_when_arranged() {
    let laid = column(&[20.0, 40.0, 30.0], 4.0);
    let boxes = Orientation::Vertical.arranged(&laid, &[2, 0, 1], false);
    assert_eq!(
        boxes.iter().map(|r| r[1]).collect::<Vec<_>>(),
        [34.0, 58.0, 0.0]
    );
    let row = [
        ('a', [70.0, 0.0, 30.0, 10.0]),
        ('b', [40.0, 0.0, 20.0, 10.0]),
        ('c', [0.0, 0.0, 30.0, 10.0]),
    ];
    let boxes = Orientation::Horizontal.arranged(&row, &['b', 'a', 'c'], true);
    assert_eq!(
        boxes.iter().map(|r| r[0]).collect::<Vec<_>>(),
        [40.0, 80.0, 0.0]
    );
}

#[test]
fn a_carried_row_follows_its_line_and_stops_at_the_ends() {
    let laid = column(&[20.0; 4], 0.0);
    let mut moves = Reorder::new(vec![0, 1, 2, 3]);
    moves.pointer_start(&1, false);
    let mut grip = Grip {
        at: [10.0, 5.0],
        pointer: [60.0, 50.0],
    };
    assert!(moves.carry(&laid, grip, false).message.is_some());
    assert_eq!(moves.order(), [0, 2, 1, 3]);
    assert_eq!(
        moves.offsets(&laid, Some(grip), false),
        [[0.0, 0.0], [0.0, 25.0], [0.0, -20.0], [0.0, 0.0]]
    );
    grip.pointer = [60.0, 900.0];
    moves.carry(&laid, grip, false);
    assert_eq!(moves.order(), [0, 2, 3, 1]);
    assert_eq!(moves.offsets(&laid, Some(grip), false)[1], [0.0, 40.0]);
    moves.pointer_end(true, Ms(0));
    assert_eq!(moves.offsets(&laid, None, false), [[0.0; 2]; 4]);
}

#[test]
fn a_carried_group_travels_as_one_block() {
    let laid = column(&[20.0; 5], 0.0);
    let mut moves = Reorder::new(vec![0, 1, 2, 3, 4]);
    moves.options.group = vec![0, 2];
    moves.pointer_start(&2, false);
    assert_eq!(moves.order(), [1, 0, 2, 3, 4]);
    let grip = Grip {
        at: [0.0, 0.0],
        pointer: [0.0, 52.0],
    };
    moves.carry(&laid, grip, false);
    assert_eq!(moves.order(), [1, 3, 0, 2, 4]);
    let offsets = moves.offsets(&laid, Some(grip), false);
    assert_eq!(offsets[2], [0.0, 12.0]);
    assert_eq!(offsets[0], [0.0, 32.0], "right above the held row");
}

#[test]
fn grid_cells_swap_corners_and_keys_reach_neighbors() {
    let cell = |at: usize, x, y| (at, [x, y, 10.0, 10.0]);
    let laid = [
        cell(0, 0.0, 0.0),
        cell(1, 12.0, 0.0),
        cell(2, 0.0, 12.0),
        cell(3, 12.0, 12.0),
        cell(4, 0.0, 24.0),
    ];
    let mut moves = Reorder::new(vec![0, 1, 2, 3, 4]);
    moves.options.orientation = Orientation::Grid { columns: 1 };
    moves.measure(&laid);
    assert_eq!(moves.options.orientation, Orientation::Grid { columns: 2 });
    assert_eq!(moves.neighbor(&1, Key::Down.into()), Some(&3));
    assert_eq!(moves.neighbor(&3, Key::Down.into()), Some(&3));
    assert_eq!(moves.neighbor(&3, Key::Other.into()), None);
    moves.grab(&0);
    assert_eq!(moves.neighbor(&1, Key::Down.into()), None);
    moves.keydown(&0, Key::Down, Ms(0));
    assert_eq!(moves.order(), [1, 2, 0, 3, 4]);
    assert_eq!(
        moves.offsets(&laid, None, false),
        [[0.0, 12.0], [-12.0, 0.0], [12.0, -12.0], [0.0; 2], [0.0; 2]]
    );
}

#[test]
fn a_settled_drop_shows_what_the_app_kept() {
    let mut moves = Reorder::new(vec![1, 2]);
    moves.grab(&1);
    moves.keydown(&1, Key::Down, Ms(0));
    let change = moves.release(Ms(0)).proposal.unwrap();
    assert_eq!(moves.order(), [2, 1]);
    moves.settle();
    assert_eq!(moves.order(), [1, 2], "the app did not apply it");
    let mut names = [(1, "a"), (9, "x"), (2, "b")];
    sort_to(&mut names, &change.value, |(key, _)| key);
    assert_eq!(names, [(2, "b"), (1, "a"), (9, "x")]);
}

#[test]
fn a_group_member_that_is_disabled_during_a_move_stays_behind() {
    let mut moves = Reorder::new(vec![1, 2, 3, 4]);
    moves.options.group = vec![1, 2];
    moves.grab(&1);
    moves.move_to(2);
    assert_eq!(moves.order(), [3, 4, 1, 2]);
    moves.options.disabled = vec![2];
    moves.rebase();
    assert_eq!(moves.order(), [2, 3, 4, 1]);
}
