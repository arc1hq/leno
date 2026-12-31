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
