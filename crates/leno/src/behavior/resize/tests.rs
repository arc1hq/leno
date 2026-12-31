use super::*;
const LANE: Rect = [0.0, 100.0, 300.0, 80.0];
fn track() -> Resize<u8> {
    Resize {
        limits: Limits {
            min: [100.0, 40.0],
            max: [600.0, 200.0],
            ..Limits::default()
        },
        ..Resize::default()
    }
}

#[test]
fn size_keys_anchor_the_opposite_edge_and_respect_limits() {
    let r = track();
    let to = |handle, key| {
        r.key(1, LANE, handle, KeyEvent::new(key))
            .map(|change| change.rect)
    };
    assert_eq!(
        to(Handle::North, Key::End),
        Some([0.0, -20.0, 300.0, 200.0])
    );
    assert_eq!(
        to(Handle::West, Key::Home),
        Some([200.0, 100.0, 100.0, 80.0])
    );
    assert_eq!(
        to(Handle::East, Key::PageUp),
        Some([0.0, 100.0, 310.0, 80.0])
    );
    assert_eq!(
        to(Handle::South, Key::PageDown),
        Some([0.0, 100.0, 300.0, 90.0])
    );
    assert_eq!(
        to(Handle::North, Key::PageUp),
        Some([0.0, 90.0, 300.0, 90.0])
    );
    assert_eq!(to(Handle::North, Key::Arrow(Arrow::Left)), None);
    assert_eq!(to(Handle::NorthEast, Key::Home), None);
    let mut alt = KeyEvent::new(Key::Arrow(Arrow::Up));
    alt.modifiers.alt = true;
    assert_eq!(r.key(1, LANE, Handle::North, alt), None);
    assert_eq!(
        Resize::default().key(1, LANE, Handle::East, KeyEvent::new(Key::End)),
        None
    );
}

#[test]
fn drawing_can_cross_the_origin_and_shift_uses_the_longer_axis() {
    let mut r = Resize::default();
    let origin = [100.0, 100.0];
    assert!(r.draw(3, origin, origin));
    assert!(!r.update([102.0, 102.0], false));
    assert!(r.finish().is_none());
    r.draw(3, origin, origin);
    r.update([70.0, 60.0], false);
    assert_eq!(r.shown(&3, None), Some([70.0, 60.0, 30.0, 40.0]));
    r.update([120.0, 180.0], true);
    assert_eq!(r.shown(&3, None), Some([100.0, 100.0, 80.0, 80.0]));
    r.limits.bounds = Some([0.0, 0.0, 150.0, 400.0]);
    r.update([180.0, 120.0], true);
    let change = r.finish().unwrap();
    assert_eq!(change.rect, [100.0, 100.0, 50.0, 50.0]);
    assert_eq!(change.handle, Handle::SouthEast);
    assert!(r.draft().is_none());
}

#[test]
fn ratio_on_one_edge_centers_the_other_axis_and_stays_inside() {
    let limits = Limits {
        bounds: Some([0.0, 0.0, 300.0, 100.0]),
        aspect: Some(2.0),
        ..Limits::default()
    };
    assert_eq!(
        resize_box([10.0, 20.0, 40.0, 20.0], Handle::East, [180.0, 0.0], limits),
        [10.0, 0.0, 120.0, 60.0]
    );
    assert_eq!(
        resize_box(
            [10.0, 20.0, 40.0, 20.0],
            Handle::Move,
            [400.0, -50.0],
            limits
        ),
        [260.0, 0.0, 40.0, 20.0]
    );
}

#[test]
fn snapping_is_live_and_cancellation_and_disable_do_not_commit() {
    let mut r = Resize::default();
    r.grid.scale = 2.0;
    r.grid.step = 4.0;
    r.begin(1, LANE, Handle::East, [0.0; 2]);
    r.snap([20.0, 0.0], false, |_, _, mut rect| {
        assert_eq!(rect, [0.0, 100.0, 310.0, 80.0]);
        rect[2] = 315.0;
        (rect, vec![[[315.0, 0.0], [315.0, 100.0]]])
    });
    assert_eq!(r.draft().unwrap().guides.len(), 1);
    assert_eq!(r.finish().unwrap().rect, [0.0, 100.0, 316.0, 80.0]);
    r.begin(1, LANE, Handle::Move, [0.0; 2]);
    r.update([10.0, 20.0], false);
    r.cancel();
    assert!(r.finish().is_none());
    r.disabled = true;
    assert!(!r.draw(1, [0.0; 2], [0.0; 2]));
}

#[test]
fn dropping_on_a_coarse_grid_preserves_limits_and_stationary_edges() {
    let mut editor = Resize::default();
    editor.grid.step = 16.0;
    editor.limits.min = [5.0, 5.0];
    editor.limits.bounds = Some([0.0, 0.0, 100.0, 100.0]);

    editor.draw(1, [3.0, 7.0], [0.0; 2]);
    editor.update([6.0, 6.0], false);
    assert_eq!(editor.finish().unwrap().rect, [3.0, 7.0, 5.0, 5.0]);

    let rect = [3.0, 7.0, 20.0, 12.0];
    editor.begin(1, rect, Handle::Move, [0.0; 2]);
    editor.update([100.0, 100.0], false);
    assert_eq!(editor.finish().unwrap().rect, [80.0, 88.0, 20.0, 12.0]);

    editor.begin(1, rect, Handle::East, [0.0; 2]);
    editor.update([12.0, 0.0], false);
    assert_eq!(editor.finish().unwrap().rect, [3.0, 7.0, 32.0, 12.0]);
}

#[test]
fn drop_preserves_the_shift_ratio_and_centers_the_passive_axis() {
    let mut editor = Resize::default();
    editor.grid.step = 8.0;
    editor.begin(1, [0.0, 0.0, 20.0, 10.0], Handle::East, [0.0; 2]);
    editor.update([6.0, 0.0], true);
    assert_eq!(editor.finish().unwrap().rect, [0.0, -1.0, 24.0, 12.0]);
}
