use super::{Number, Step};

fn shown(number: Number, value: Option<f64>) -> String {
    value.map_or_else(String::new, |value| number.format(value))
}

#[test]
fn formats_without_binary_noise() {
    let number = Number::new().step(0.1);
    let mut value = Some(0.0);
    for _ in 0..3 {
        value = number.step_by(value, Step::Up);
    }
    assert_eq!(shown(number, value), "0.3");
    assert_eq!(number.format(-0.0), "0");
    assert_eq!(Number::new().decimals(1).format(-0.04), "0.0");
    assert_eq!(number.format(1_200.0), "1200");
}

#[test]
fn groups_thousands() {
    let number = Number::new().grouped().decimals(2);
    for (value, text) in [
        (7.0, "7.00"),
        (999.0, "999.00"),
        (1_000.0, "1,000.00"),
        (-1_234_567.891, "-1,234,567.89"),
    ] {
        assert_eq!(number.format(value), text);
        assert_eq!(
            number.settle(text, None).map(|v| number.format(v)),
            Some(text.into())
        );
    }
}

#[test]
fn blocks_text_that_cannot_become_a_number() {
    let any = Number::new();
    for text in ["", "-", "-1.", "1,0", ".5", "+5", "\u{2212}3"] {
        assert!(any.allows(text), "{text}");
    }
    for text in ["1.2.3", "1-", "+-1", "e5", "inf", "٣"] {
        assert!(!any.allows(text), "{text}");
    }
    assert!(!any.range(0.0, 9.0).allows("-1"));
    assert!(!any.decimals(0).allows("1."));
}

#[test]
fn settles_typed_text() {
    let number = Number::new().range(1.0, 20.0).decimals(0);
    assert_eq!(number.settle("  ", Some(4.0)), None);
    assert_eq!(number.settle("-", Some(4.0)), Some(4.0));
    assert_eq!(number.settle(".", Some(4.0)), Some(4.0));
    assert_eq!(number.settle("0", Some(4.0)), Some(1.0));
    assert_eq!(number.settle("99", None), Some(20.0));
    assert_eq!(number.settle("7.6", None), Some(8.0));
    for text in ["nan", "inf", "1e3", "--1"] {
        assert_eq!(number.parse(text), None, "{text}");
    }
}

#[test]
fn steps_land_on_stops() {
    let number = Number::new().range(0.0, 10.0).step(4.0);
    assert_eq!(number.step_by(Some(5.0), Step::Up), Some(8.0));
    assert_eq!(number.step_by(Some(5.0), Step::Down), Some(4.0));
    assert_eq!(number.step_by(Some(8.0), Step::Up), Some(10.0));
    assert_eq!(number.step_by(Some(10.0), Step::Down), Some(8.0));
    assert_eq!(number.step_by(Some(0.0), Step::PageUp), Some(10.0));
    assert_eq!(number.step_by(Some(3.0), Step::Max), Some(10.0));
}

#[test]
fn an_empty_field_starts_at_the_nearest_allowed_number() {
    assert_eq!(Number::new().step_by(None, Step::Up), Some(0.0));
    assert_eq!(
        Number::new().range(3.0, 9.0).step_by(None, Step::Down),
        Some(3.0)
    );
    assert_eq!(
        Number::new().range(-9.0, -3.0).step_by(None, Step::Up),
        Some(-3.0)
    );
    assert_eq!(Number::new().step_by(None, Step::Max), Some(0.0));
}

#[test]
fn buttons_stop_at_the_limits() {
    let number = Number::new().range(0.0, 2.0);
    assert!(!number.can(Some(0.0), Step::Down));
    assert!(number.can(Some(0.0), Step::Up));
    assert!(!number.can(Some(2.0), Step::Up));
    assert!(number.can(None, Step::Down));
    assert!(!Number::new().can(Some(5.0), Step::Max));
}

#[test]
fn bad_configuration_stays_usable() {
    let number = Number::new().range(5.0, 1.0).step(0.0).page(f64::NAN);
    assert_eq!(number.step_by(Some(5.0), Step::Up), Some(5.0));
    let open = Number::new().range(f64::NAN, f64::NAN).step(-1.0);
    assert_eq!(open.step_by(Some(1.0), Step::Up), Some(2.0));
}

#[test]
fn steps_finer_than_the_decimals_still_move() {
    for step in [0.01, 0.25] {
        let number = Number::new().step(step).decimals(1);
        for (direction, sign) in [(Step::Up, 1.0), (Step::Down, -1.0)] {
            let mut value = Some(0.0);
            for _ in 0..6 {
                let next = number.step_by(value, direction);
                assert!(next > value && sign > 0.0 || next < value && sign < 0.0);
                value = next;
            }
        }
    }
}

#[test]
fn a_number_too_long_to_hold_settles_at_its_limit() {
    let digits = "9".repeat(400);
    let number = Number::new().range(-5.0, 10.0);
    assert_eq!(number.settle(&digits, Some(1.0)), Some(10.0));
    assert_eq!(number.settle(&format!("-{digits}"), Some(1.0)), Some(-5.0));
    assert_eq!(Number::new().settle(&digits, Some(1.0)), Some(1.0));
}
