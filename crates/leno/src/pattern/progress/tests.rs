use super::{Progress, Status};

#[test]
fn a_value_clamps_into_its_range_and_decides_the_status() {
    let cases = [
        (
            Some(50.0),
            Some(50.0),
            Status::Progressing,
            Some(0.5),
            "50%",
        ),
        (
            Some(140.0),
            Some(100.0),
            Status::Complete,
            Some(1.0),
            "100%",
        ),
        (Some(-5.0), Some(0.0), Status::Progressing, Some(0.0), "0%"),
        (
            Some(99.6),
            Some(99.6),
            Status::Progressing,
            Some(0.996),
            "100%",
        ),
        (None, None, Status::Indeterminate, None, ""),
        (Some(f64::NAN), None, Status::Indeterminate, None, ""),
    ];
    for (value, clamped, status, fraction, text) in cases {
        let progress = Progress::new(value);
        assert_eq!(progress.value(), clamped, "{value:?}");
        assert_eq!(progress.status(), status, "{value:?}");
        assert_eq!(progress.fraction(), fraction, "{value:?}");
        assert_eq!(
            progress.value_text(None).unwrap_or_default(),
            text,
            "{value:?}"
        );
    }
}

#[test]
fn a_custom_range_measures_from_its_min_and_an_empty_one_shows_nothing_filled() {
    let files = Progress::new(Some(15.0)).range(10.0, 30.0);
    assert_eq!(files.fraction(), Some(0.25));
    assert_eq!(files.value_text(None).as_deref(), Some("25%"));
    let count = |value: f64| format!("{value:.0} of 30");
    assert_eq!(files.value_text(Some(&count)).as_deref(), Some("15 of 30"));
    let empty = Progress::new(Some(4.0)).range(5.0, 5.0);
    assert_eq!(empty.fraction(), Some(0.0));
    assert_eq!(empty.status(), Status::Complete);
    let backwards = Progress::new(Some(7.0)).range(10.0, 0.0);
    assert_eq!(backwards.value(), Some(7.0));
}

#[test]
fn descending_progress_completes_only_at_the_end_of_its_range() {
    let progress = Progress::new(Some(7.0)).range(10.0, 0.0);
    assert_eq!(progress.status(), Status::Progressing);
    assert_eq!(progress.fraction(), Some(0.3));
    assert_eq!(
        Progress::new(Some(-1.0)).range(10.0, 0.0).status(),
        Status::Complete
    );
}

#[test]
fn invalid_bounds_and_overflowing_spans_produce_finite_fractions() {
    let progress = Progress::new(Some(50.0)).range(f64::NAN, f64::INFINITY);
    assert_eq!(progress.fraction(), Some(0.5));
    let progress = Progress::new(Some(0.0)).range(-f64::MAX, f64::MAX);
    assert_eq!(progress.fraction(), Some(0.5));
    assert_eq!(
        Progress::new(Some(f64::MAX))
            .range(-f64::MAX, f64::MAX)
            .fraction(),
        Some(1.0)
    );
}
