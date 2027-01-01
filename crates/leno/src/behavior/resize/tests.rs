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

#[test]
fn arrow_keys_resize_a_draft_on_the_grid_until_it_is_kept_or_put_back() {
    let mut r = track();
    r.grid.step = 20.0;
    assert!(!r.push([20.0, 0.0]));
    assert!(r.begin(1, LANE, Handle::SouthEast, [0.0; 2]));
    assert!(r.active());
    r.push([-250.0, 0.0]);
    assert_eq!(r.shown(&1, None), Some([0.0, 100.0, 100.0, 80.0]));
    r.push([20.0, 0.0]);
    r.push([0.0, 20.0]);
    let change = r.finish().unwrap();
    assert_eq!(change.rect, [0.0, 100.0, 120.0, 100.0]);
    assert_eq!(change.reason, Reason::ResizeKey);

    r.begin(1, LANE, Handle::SouthEast, [0.0; 2]);
    r.push([20.0, 0.0]);
    r.cancel();
    assert!(r.finish().is_none());
}

#[test]
fn a_settled_draft_shows_where_it_will_be_dropped() {
    let mut r = track();
    r.grid.step = 20.0;
    r.begin(1, LANE, Handle::East, [300.0, 0.0]);
    r.update([327.0, 0.0], false);
    assert_eq!(r.shown(&1, None), Some([0.0, 100.0, 327.0, 80.0]));
    r.settle();
    let shown = r.shown(&1, None);
    assert_eq!(shown, Some([0.0, 100.0, 320.0, 80.0]));
    assert_eq!(r.finish().map(|change| change.rect), shown);
}

#[test]
fn handles_surround_a_box_and_leave_its_middle_free() {
    let small = [10.0, 20.0, 16.0, 40.0];
    assert_eq!(Handle::SouthEast.point(small), [26.0, 60.0]);
    assert_eq!(Handle::North.point(small), [18.0, 20.0]);
    // Six outside, and a quarter of the width inside.
    assert_eq!(Handle::West.area(small, 6.0), [4.0, 20.0, 10.0, 40.0]);
    assert_eq!(Handle::NorthEast.area(small, 6.0), [22.0, 14.0, 10.0, 12.0]);
    assert_eq!(Handle::Move.area(small, 6.0), small);
    for handle in Handle::AROUND {
        let [x, y, w, h] = handle.area(small, 6.0);
        let [at_x, at_y] = handle.point(small);
        assert!((x..=x + w).contains(&at_x) && (y..=y + h).contains(&at_y));
        assert!(!(x < 18.0 && 18.0 < x + w && y < 40.0 && 40.0 < y + h));
    }
}
