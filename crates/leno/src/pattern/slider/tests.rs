use super::{Key, Steps, nearest, travel};

const PERCENT: Steps = Steps::new(0.0, 100.0, 5.0);

#[test]
fn a_key_rounds_to_the_step_grid_before_it_steps() {
    assert_eq!(PERCENT.key(&[13.0], 0, Key::More), Some(vec![20.0]));
    assert_eq!(PERCENT.key(&[13.0], 0, Key::Less), Some(vec![10.0]));
    assert_eq!(PERCENT.key(&[95.0], 0, Key::MoreLarge), Some(vec![100.0]));
    assert_eq!(PERCENT.key(&[100.0], 0, Key::More), None);
    let coarse = PERCENT.large_step(25.0);
    assert_eq!(coarse.key(&[50.0], 0, Key::LessLarge), Some(vec![25.0]));
}

#[test]
fn home_and_end_stop_at_the_neighbour_less_the_gap() {
    let range = PERCENT.min_steps_between(2);
    assert_eq!(
        range.key(&[20.0, 60.0], 1, Key::Home),
        Some(vec![20.0, 30.0])
    );
    assert_eq!(
        range.key(&[20.0, 60.0], 0, Key::End),
        Some(vec![50.0, 60.0])
    );
    assert_eq!(
        range.key(&[20.0, 60.0], 0, Key::Home),
        Some(vec![0.0, 60.0])
    );
    assert_eq!(
        range.key(&[20.0, 60.0], 1, Key::End),
        Some(vec![20.0, 100.0])
    );
}

#[test]
fn a_key_that_would_break_the_gap_is_ignored_and_without_one_thumbs_meet() {
    let range = PERCENT.min_steps_between(2);
    assert_eq!(range.key(&[20.0, 30.0], 0, Key::More), None);
    assert_eq!(range.key(&[20.0, 30.0], 1, Key::Less), None);
    assert_eq!(
        PERCENT.key(&[20.0, 22.0], 0, Key::More),
        Some(vec![22.0, 22.0])
    );
}

#[test]
fn a_drag_pushes_the_neighbour_and_leaves_it_where_it_was_pushed() {
    let range = PERCENT.min_steps_between(1);
    let pushed = range.drag(&[20.0, 40.0], 0, 52.0);
    assert_eq!(pushed, vec![50.0, 55.0]);
    assert_eq!(range.drag(&pushed, 0, 10.0), vec![10.0, 55.0]);
    assert_eq!(range.drag(&[20.0, 40.0], 1, 0.0), vec![0.0, 5.0]);
    assert_eq!(range.drag(&[20.0, 40.0], 0, 100.0), vec![95.0, 100.0]);
    let thirds = Steps::new(0.0, 100.0, 3.0).min_steps_between(1);
    assert_eq!(thirds.drag(&[20.0, 40.0], 0, 100.0), vec![96.0, 99.0]);
}

#[test]
fn a_track_press_moves_the_nearest_enabled_thumb() {
    assert_eq!(nearest(&[20.0, 60.0], &[], 45.0), Some(1));
    assert_eq!(nearest(&[20.0, 60.0], &[], 40.0), Some(1));
    assert_eq!(nearest(&[20.0, 60.0], &[true, false], 55.0), Some(0));
    assert_eq!(nearest(&[100.0, 100.0], &[], 70.0), Some(0));
    assert_eq!(nearest(&[0.0, 0.0], &[], 30.0), Some(1));
    assert_eq!(
        PERCENT.press(&[20.0, 60.0], &[], 47.0),
        Some((1, vec![20.0, 45.0]))
    );
}

#[test]
fn travel_reaches_both_ends_where_an_inset_thumb_stops() {
    assert_eq!(travel(6.0, 112.0, 6.0), 0.0);
    assert_eq!(travel(56.0, 112.0, 6.0), 0.5);
    assert_eq!(travel(106.0, 112.0, 6.0), 1.0);
    assert_eq!(travel(25.0, 100.0, 0.0), 0.25);
    assert_eq!(travel(5.0, 12.0, 6.0), 0.0);
}
