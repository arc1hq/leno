use super::swipe::{Input, Wheel};
use super::*;

const SNAPS: [SnapPoint; 2] = [SnapPoint::Points(400.0), SnapPoint::Points(800.0)];

fn room(available: f32, content: f32) -> Room {
    let limit = content;
    Room {
        available,
        content,
        limit,
    }
}

fn stops() -> Stops {
    Stops::measure(&SNAPS, room(1000.0, 800.0))
}

fn extents(stops: &Stops) -> Vec<f32> {
    stops.iter().map(|stop| stop.extent).collect()
}

/// Presses at 0 ms and moves to each vertical position.
fn drag(from: f32, closable: bool, moves: &[(u64, f32)]) -> SnapDrag {
    let mut drag = SnapDrag::new(Side::Bottom, stops(), from).closable(closable);
    drag.on(Input::Down { now: Ms(0) });
    for &(now, dy) in moves {
        let now = Ms(now);
        assert_eq!(drag.on(Input::Move { dx: 0.0, dy, now }), None);
    }
    drag
}

fn land(from: f32, closable: bool, moves: &[(u64, f32)], up: u64) -> Landing {
    let release = drag(from, closable, moves).on(Input::Up { now: Ms(up) });
    release.unwrap().landing
}

#[test]
fn snap_points_resolve_against_the_space_and_the_content() {
    let points = [
        SnapPoint::Fraction(0.9),
        SnapPoint::Points(200.0),
        SnapPoint::Fraction(0.5),
    ];
    let tall = Stops::measure(&points, room(800.0, 2000.0));
    assert_eq!(extents(&tall), [200.0, 400.0, 720.0]);
    assert_eq!(tall.find(SnapPoint::Fraction(0.5)), Some(1));
    assert_eq!(tall.find(SnapPoint::Content), None);

    let odd = [SnapPoint::Points(-1.0), SnapPoint::Points(f32::NAN)];
    assert!(Stops::measure(&odd, room(800.0, 300.0)).is_empty());
    let unmeasured = Stops::measure(
        &[SnapPoint::Content, SnapPoint::Fraction(0.5)],
        room(800.0, f32::INFINITY),
    );
    assert_eq!(extents(&unmeasured), [400.0]);
}

#[test]
fn points_at_the_same_size_share_a_stop_and_stay_findable() {
    let points = [
        SnapPoint::Fraction(0.5),
        SnapPoint::Content,
        SnapPoint::Fraction(1.0),
    ];
    let short = Stops::measure(&points, room(800.0, 300.0));
    assert_eq!(extents(&short), [300.0]);
    assert_eq!(short.get(0).unwrap().point, SnapPoint::Fraction(1.0));
    for point in points {
        assert_eq!(short.find(point), Some(0));
    }
}

#[test]
fn keys_step_between_stops_and_a_press_goes_around() {
    let stops = stops();
    assert_eq!(stops.step(0, Step::Cycle), Some(1));
    assert_eq!(stops.step(1, Step::Cycle), Some(0));
    assert_eq!(stops.step(1, Step::Expand), Some(1));
    assert_eq!(stops.step(0, Step::Collapse), Some(0));
    assert_eq!(stops.step(0, Step::Last), Some(1));
    assert_eq!(Stops::default().step(0, Step::First), None);

    let key = |arrow, side| Step::from_key(Key::Arrow(arrow), side);
    assert_eq!(key(Arrow::Up, Side::Bottom), Some(Step::Expand));
    assert_eq!(key(Arrow::Up, Side::Top), Some(Step::Collapse));
    assert_eq!(key(Arrow::Right, Side::Left), Some(Step::Expand));
    assert_eq!(key(Arrow::Right, Side::Right), Some(Step::Collapse));
    assert_eq!(key(Arrow::Left, Side::Bottom), None);
    assert_eq!(Step::from_key(Key::Home, Side::Left), Some(Step::First));
}

#[test]
fn a_fling_lands_where_it_would_stop() {
    let places = [0.0, 300.0, 600.0, 800.0];
    let fling = Fling {
        rate: 0.998,
        min_speed: 300.0,
        skips: true,
    };
    assert_eq!(fling.land(&places, 420.0, 100.0), Some(1));
    assert_eq!(fling.land(&places, 480.0, -100.0), Some(2));
    assert_eq!(fling.land(&places, 310.0, 1000.0), Some(3));
    let short = Fling { rate: 0.9, ..fling };
    assert_eq!(short.land(&places, 320.0, 310.0), Some(2));
    let careful = Fling {
        skips: false,
        ..fling
    };
    assert_eq!(careful.land(&places, 310.0, 2000.0), Some(2));
    assert_eq!(fling.land(&places, 290.0, -800.0), Some(0));
    assert_eq!(fling.land(&places, 800.0, 9000.0), Some(3));
    assert_eq!(fling.land(&[], 0.0, 0.0), None);
}

#[test]
fn a_slow_release_settles_on_the_nearest_stop() {
    assert_eq!(land(400.0, true, &[(500, -150.0)], 2000), Landing::Stop(0));
    assert_eq!(land(400.0, true, &[(500, -250.0)], 2000), Landing::Stop(1));
    assert_eq!(land(400.0, true, &[(500, 250.0)], 2000), Landing::Close);
}

#[test]
fn a_flick_moves_on_by_a_stop_and_hands_its_speed_over() {
    let mut up = drag(400.0, true, &[(50, -60.0)]);
    assert_eq!(up.extent(), 460.0);
    let release = up.on(Input::Up { now: Ms(50) }).unwrap();
    assert_eq!(release.landing, Landing::Stop(1));
    assert!((release.speed - 1200.0).abs() < 1.0);
    assert_eq!(land(400.0, true, &[(50, 60.0)], 50), Landing::Close);
    assert_eq!(land(800.0, true, &[(50, 60.0)], 50), Landing::Stop(0));
}

#[test]
fn a_panel_that_cannot_close_resists_and_reports_the_wish() {
    let mut held = drag(400.0, false, &[(500, 300.0)]);
    assert!(held.extent() > 400.0 - BAND && held.extent() < 380.0);
    let release = held.on(Input::Up { now: Ms(2000) }).unwrap();
    assert_eq!(release.landing, Landing::Refused);
    assert_eq!(land(400.0, false, &[(500, 60.0)], 2000), Landing::Stop(0));
}

#[test]
fn past_the_largest_stop_the_panel_stretches_but_never_far() {
    let mut pulled = drag(800.0, true, &[(500, -2000.0)]);
    assert!(pulled.extent() > 820.0 && pulled.extent() < 800.0 + BAND);

    let shown = pulled.extent();
    let again = SnapDrag::new(Side::Bottom, stops(), shown);
    assert!(
        (again.extent() - shown).abs() < 0.1,
        "picked up in the band"
    );

    let release = pulled.on(Input::Up { now: Ms(500) }).unwrap();
    assert_eq!(release.landing, Landing::Stop(1));
    assert!(release.speed < 10.0);
}

#[test]
fn a_press_a_cancel_and_a_sideways_drag_leave_the_panel_where_it_was() {
    assert_eq!(land(570.0, true, &[], 100), Landing::Stay);
    assert_eq!(land(570.0, true, &[(50, 2.0)], 100), Landing::Stay);
    let canceled = drag(400.0, true, &[(50, 300.0)]).on(Input::Cancel);
    assert_eq!(canceled.unwrap().landing, Landing::Stay);

    let mut sideways = drag(400.0, true, &[]);
    let (dx, dy, now) = (30.0, 5.0, Ms(10));
    sideways.on(Input::Move { dx, dy, now });
    assert!(!sideways.taking());
    assert_eq!(sideways.extent(), 400.0);
}

#[test]
fn every_side_grows_away_from_its_edge() {
    for (side, dx, dy) in [
        (Side::Bottom, 0.0, -50.0),
        (Side::Top, 0.0, 50.0),
        (Side::Left, 50.0, 0.0),
        (Side::Right, -50.0, 0.0),
    ] {
        let mut drag = SnapDrag::new(side, stops(), 400.0);
        drag.on(Input::Down { now: Ms(0) });
        let now = Ms(40);
        drag.on(Input::Move { dx, dy, now });
        assert_eq!(drag.extent(), 450.0, "{side:?}");
        let release = drag.on(Input::Up { now }).unwrap();
        assert_eq!(release.landing, Landing::Stop(1), "{side:?}");
    }
}

#[test]
fn two_fingers_drag_it_and_a_lost_end_still_lands() {
    let mut drag = SnapDrag::new(Side::Bottom, stops(), 400.0);
    for (phase, now) in [(Wheel::Began, 0), (Wheel::Moved, 100)] {
        let (dx, dy, now) = (0.0, -150.0, Ms(now));
        drag.on(Input::Wheel { dx, dy, phase, now });
    }
    assert_eq!(drag.extent(), 700.0);
    let now = drag.wake_at().unwrap();
    let release = drag.on(Input::Wake { now }).unwrap();
    assert_eq!(release.landing, Landing::Stop(1));
}

#[test]
fn new_stops_apply_to_a_drag_under_way() {
    let mut drag = drag(400.0, true, &[(500, -300.0)]);
    drag.set_stops(Stops::measure(&SNAPS, room(1000.0, 500.0)));
    assert!(drag.extent() < 500.0 + BAND);
    let release = drag.on(Input::Up { now: Ms(2000) }).unwrap();
    assert_eq!(release.landing, Landing::Stop(1));
}

#[test]
fn a_panel_without_stops_stays_as_it_is() {
    for shown in [300.0, 0.0, -5.0, f32::NAN] {
        let mut drag = SnapDrag::new(Side::Bottom, Stops::default(), shown);
        drag.on(Input::Down { now: Ms(0) });
        let (dx, dy, now) = (0.0, 90.0, Ms(50));
        drag.on(Input::Move { dx, dy, now });
        assert!(drag.extent().is_finite());
        let release = drag.on(Input::Up { now }).unwrap();
        assert_eq!(release.landing, Landing::Stay);
    }
}

#[test]
fn the_limit_caps_every_stop_and_the_content_does_not() {
    let points = [
        SnapPoint::Content,
        SnapPoint::Fraction(0.5),
        SnapPoint::Fraction(1.0),
    ];
    let room = Room {
        available: 800.0,
        content: 200.0,
        limit: 700.0,
    };
    let short = Stops::measure(&points, room);
    assert_eq!(extents(&short), [200.0, 400.0, 700.0]);
    let long = Room {
        content: 2000.0,
        ..room
    };
    let long = Stops::measure(&points, long);
    assert_eq!(extents(&long), [400.0, 700.0]);
    assert_eq!(long.find(SnapPoint::Content), Some(1));
}

#[test]
fn a_size_finds_its_nearest_stop() {
    assert_eq!(stops().nearest(0.0), Some(0));
    assert_eq!(stops().nearest(610.0), Some(1));
    assert_eq!(Stops::default().nearest(610.0), None);
}

#[test]
fn the_backdrop_follows_the_size() {
    let stops = stops();
    let shade = |extent, clear| stops.shade(extent, clear);
    assert_eq!(shade(0.0, None), 0.0);
    assert_eq!(shade(100.0, None), 0.25);
    assert_eq!(shade(820.0, None), 1.0);
    assert_eq!(shade(400.0, Some(0)), 0.0);
    assert_eq!(shade(500.0, Some(0)), 0.25);
    assert_eq!(shade(800.0, Some(0)), 1.0);
    // The page stays usable at every stop.
    assert_eq!(shade(800.0, Some(1)), 0.0);
    assert_eq!(Stops::default().shade(800.0, None), 0.0);
}
