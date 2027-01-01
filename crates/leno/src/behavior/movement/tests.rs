use super::*;

#[test]
fn threshold_uses_screen_units_and_snap_precedes_drop_constraints() {
    let mut m = Movement::default();
    m.grid.scale = 2.0;
    m.grid.step = 5.0;
    let mut first = Item::new("a", [0.0; 2]);
    first.bounds = Some([0.0, 0.0, 9.0, 10.0]);
    let mut disabled = Item::new("c", [0.0; 2]);
    disabled.enabled = false;
    let items = [first, Item::new("b", [3.0, 6.0]), disabled];
    assert!(m.begin([2.0, 1.0], &items));
    assert!(!m.update([4.0, 3.0]));
    let guide = [[0.0, 0.0], [5.0, 0.0]];
    assert!(m.snap([24.0, 3.0], |keys, d| {
        assert_eq!(keys, ["a", "b"]);
        assert_eq!(d, [11.0, 1.0]);
        ([12.0, -1.0], vec![guide])
    }));
    assert_eq!(m.offset(&"c"), None);
    assert_eq!(m.draft().unwrap().guides, [guide]);
    let change = m.finish(&items).unwrap();
    assert_eq!(change.positions, [("a", [9.0, 0.0]), ("b", [15.0, 5.0])]);
    assert_eq!(
        change.message("A").as_deref(),
        Some("2 items moved to 9, 0.")
    );
    assert!(m.draft().is_none());
    assert!(m.finish(&items).is_none());
}

#[test]
fn cancel_leaves_positions_alone_and_arrows_preserve_fractional_steps() {
    let mut m = Movement::default();
    m.grid.step = 0.5;
    let items = [Item::new(9, [5.0, 1.0])];
    m.begin([0.0; 2], &items);
    m.update([6.0; 2]);
    m.cancel();
    assert!(m.finish(&items).is_none());
    let mut event = KeyEvent::new(Key::Arrow(Arrow::Right));
    assert!(m.key(&items, event).is_none());
    event.modifiers.alt = true;
    assert_eq!(m.key(&items, event).unwrap().positions, [(9, [5.5, 1.0])]);
    event.modifiers.shift = true;
    event.key = Key::Arrow(Arrow::Up);
    assert_eq!(m.key(&items, event).unwrap().positions, [(9, [5.0, -4.0])]);
    assert_eq!(
        move_to(&items[0], [-4.5, 2.0]).unwrap().positions,
        [(9, [-4.0, 2.0])]
    );
}

#[test]
fn a_group_keeps_its_shape_and_stops_where_any_item_meets_its_bounds() {
    let grid = Grid {
        step: 10.0,
        ..Grid::default()
    };
    let mut first = Item::new("a", [3.0, 4.0]);
    let mut second = Item::new("b", [50.0, 0.0]);
    let free = [first.clone(), second.clone()];
    // The first item lands on the grid. An axis that did not move stays off it.
    assert_eq!(together(&free, [12.0, 0.0], grid), [17.0, 0.0]);

    second.bounds = Some([0.0, 0.0, 60.0, 60.0]);
    first.bounds = Some([0.0, 0.0, 200.0, 200.0]);
    let bound = [first, second];
    assert_eq!(together(&bound, [90.0, 40.0], grid), [10.0, 36.0]);
    assert_eq!(together(&bound, [-90.0, -40.0], grid), [-3.0, 0.0]);
}

#[test]
fn an_item_outside_its_bounds_can_only_come_closer() {
    let mut item = Item::new(1, [120.0, 0.0]);
    item.bounds = Some([0.0, 0.0, 100.0, 100.0]);
    let by = |offset| together(std::slice::from_ref(&item), offset, Grid::default());
    assert_eq!(by([30.0, 0.0]), [0.0, 0.0]);
    assert_eq!(by([-40.0, 0.0]), [-40.0, 0.0]);
}

#[test]
fn aligning_pulls_each_axis_to_the_nearest_line_and_draws_through_both() {
    let other = [100.0, 200.0, 40.0, 20.0];
    // The left edges are 3 apart. No horizontal line is near.
    let (by, guides) = align([103.0, 0.0, 60.0, 30.0], [other], 5.0);
    assert_eq!(by, [-3.0, 0.0]);
    assert_eq!(guides, [[[100.0, 0.0], [100.0, 220.0]]]);
    // Centers line up too.
    let (by, guides) = align([91.0, 0.0, 60.0, 30.0], [other], 5.0);
    assert_eq!(by, [-1.0, 0.0]);
    assert_eq!(guides, [[[120.0, 0.0], [120.0, 220.0]]]);
    assert_eq!(
        align([170.0, 0.0, 60.0, 30.0], [other], 5.0),
        ([0.0; 2], vec![])
    );
    assert_eq!(
        align([100.0, 0.0, 60.0, 30.0], [other], 0.0),
        ([0.0; 2], vec![])
    );
}

#[test]
fn arrow_keys_move_a_draft_until_it_is_kept_or_put_back() {
    let items = [Item::new("a", [0.0; 2]), Item::new("b", [5.0, 5.0])];
    let mut movement = Movement::default();
    assert!(!movement.push([1.0, 0.0]));
    assert!(movement.begin([0.0; 2], &items));
    assert!(movement.active());
    movement.push([10.0, 0.0]);
    movement.push([0.0, -2.0]);
    assert_eq!(movement.offset(&"b"), Some([10.0, -2.0]));
    let change = movement.release(&items).unwrap();
    assert_eq!(change.reason, Reason::MoveKey);
    assert_eq!(change.positions, [("a", [10.0, -2.0]), ("b", [15.0, 3.0])]);
    assert!(!movement.active());

    movement.begin([0.0; 2], &items);
    movement.push([10.0, 0.0]);
    movement.cancel();
    assert!(movement.release(&items).is_none());
}

#[test]
fn a_release_keeps_the_offset_on_screen_and_skips_items_that_went_away() {
    let items = [Item::new("a", [0.5, 0.0]), Item::new("b", [5.0, 5.0])];
    let mut movement = Movement::default();
    movement.begin([0.0; 2], &items);
    movement.snap([8.0, 0.0], |_, _| ([7.25, 0.0], vec![]));
    let change = movement.release(&items[1..]).unwrap();
    assert_eq!(change.reason, Reason::Drag);
    assert_eq!(change.positions, [("b", [12.25, 5.0])]);
}

#[test]
fn a_guide_outside_the_bounds_does_not_pull() {
    let mut item = Item::new(1, [0.0; 2]);
    item.bounds = Some([0.0, 0.0, 50.0, 50.0]);
    let other = [52.0, 100.0, 10.0, 10.0];
    let whole = Some([0.0, 0.0, 10.0, 10.0]);
    let items = [item];
    let at = |offset| land(&items, whole, [other], offset, Grid::default(), 5.0);
    assert_eq!(at([41.0, 0.0]).1.len(), 1);
    assert_eq!(at([50.0, 0.0]), ([50.0, 0.0], vec![]));
}
