use super::*;

#[test]
fn estimates_release_speed_and_stops_after_a_pause() {
    let mut tracker = VelocityTracker::new();
    for (t, x) in [(0, 0.0), (10, 1.0), (20, 4.0), (30, 9.0), (29, 400.0)] {
        tracker.add(Ms(t), x);
    }
    assert!((tracker.velocity(Ms(30)) - 0.6).abs() < 1e-5);
    assert!(tracker.velocity(Ms(71)).abs() < f32::EPSILON);
    tracker.add(Ms(111), 0.0);
    assert!(tracker.velocity(Ms(111)).abs() < f32::EPSILON);
    tracker.add(Ms(112), -100.0);
    assert!((tracker.velocity(Ms(112)) + 8.0).abs() < f32::EPSILON);
    tracker.reset();
    assert!(tracker.velocity(Ms(112)).abs() < f32::EPSILON);
}

#[test]
fn three_samples_fit_a_line_and_a_short_buffer_forgets_old_samples() {
    let mut tracker = VelocityTracker::with_config(Tracking {
        capacity: 3,
        ..Tracking::default()
    });
    for (t, x) in [(0, 999.0), (10, 0.0), (20, 20.0), (30, 20.0)] {
        tracker.add(Ms(t), x);
    }
    assert!((tracker.velocity(Ms(30)) - 1.0).abs() < 1e-5);
}
