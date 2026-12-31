use super::*;

#[test]
fn damped_springs_preserve_starting_conditions_and_settle() {
    for damping in [0.5, 1.0, 2.0] {
        let spring = Spring::new(0.3, damping, 12.0, -0.5).unwrap();
        let (x, v) = spring.sample(0.0);
        assert!((x - 12.0).abs() < 1e-8 && (v + 0.5).abs() < 1e-8);
        let (x, v) = spring.sample(10000.0);
        assert!(x.abs() < 1e-8 && v.abs() < 1e-8);
    }
}

#[test]
fn sectors_resist_jitter_and_wrap_around_the_top() {
    assert_eq!(sector_of([0.0, 2.0], 4, 18.0, 0.0), None);
    assert_eq!(sector_of([-2.0, -32.0], 4, 18.0, 0.0), Some(0));
    assert_eq!(sector_of([20.0, 0.0], 4, 18.0, 0.0), Some(1));
    assert_eq!(sector_of([20.0, 0.0], 4, 18.0, 0.25), Some(0));
    assert!(rubber_band(200.0, 100.0) < 100.0);
    assert!((project_distance(2.0, 0.5).unwrap() - 2.0).abs() < 1e-6);
    assert_eq!(project_distance(1.0, 1.0), None);
}
