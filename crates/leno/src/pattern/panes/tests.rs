use super::{Key, Pane, Panes};

fn close(sizes: &[f32], expected: &[f32]) {
    assert_eq!(sizes.len(), expected.len());
    for (a, b) in sizes.iter().zip(expected) {
        assert!((a - b).abs() < 0.05, "{sizes:?} is not {expected:?}");
    }
}

fn three() -> Panes {
    Panes::new([
        Pane::new(0.2).min(100.0).collapsible(),
        Pane::new(0.5).min(200.0),
        Pane::new(0.3).min(100.0).max(400.0),
    ])
}

fn dragged(divider: usize, by: f32) -> Vec<f32> {
    let mut panes = three();
    assert!(panes.begin(divider, 1_000.0));
    panes.drag(by);
    panes.finish();
    panes.sizes(1_000.0)
}

#[test]
fn a_drag_moves_one_divider() {
    close(&dragged(0, 60.0), &[260.0, 440.0, 300.0]);
    close(&dragged(1, -60.0), &[200.0, 440.0, 360.0]);
}

#[test]
fn a_drag_pushes_past_a_pane_at_its_minimum() {
    close(&dragged(0, 400.0), &[600.0, 200.0, 200.0]);
    close(&dragged(0, 900.0), &[700.0, 200.0, 100.0]);
}

#[test]
fn a_pane_stops_at_its_maximum() {
    close(&dragged(1, -300.0), &[200.0, 400.0, 400.0]);
}

#[test]
fn a_collapsible_pane_holds_its_minimum_then_closes() {
    close(&dragged(0, -120.0), &[100.0, 600.0, 300.0]);
    close(&dragged(0, -170.0), &[0.0, 700.0, 300.0]);
}

#[test]
fn a_collapsed_pane_opens_at_its_minimum() {
    let mut panes = three();
    assert!(panes.toggle(0, 1_000.0));
    assert!(panes.collapsed(0));
    panes.begin(0, 1_000.0);
    assert!(!panes.drag(40.0));
    assert!(panes.drag(60.0));
    close(&panes.sizes(1_000.0), &[100.0, 600.0, 300.0]);
}

#[test]
fn a_drag_is_measured_from_where_it_began() {
    let mut panes = three();
    panes.begin(0, 1_000.0);
    panes.drag(700.0);
    panes.drag(10.0);
    close(&panes.sizes(1_000.0), &[210.0, 490.0, 300.0]);
    panes.cancel();
    close(&panes.sizes(1_000.0), &[200.0, 500.0, 300.0]);
    assert!(!panes.drag(10.0));
}

#[test]
fn toggle_restores_the_last_size() {
    let mut panes = three();
    panes.key(0, Key::Forward { large: true }, 1_000.0);
    assert!(panes.key(0, Key::Toggle, 1_000.0));
    close(&panes.sizes(1_000.0), &[0.0, 700.0, 300.0]);
    assert!(panes.key(0, Key::Toggle, 1_000.0));
    close(&panes.sizes(1_000.0), &[250.0, 450.0, 300.0]);
    assert!(!panes.toggle(1, 1_000.0));
}

#[test]
fn a_pane_dragged_shut_reopens_where_the_drag_began() {
    let mut panes = three();
    panes.begin(0, 1_000.0);
    panes.drag(-90.0);
    panes.drag(-190.0);
    panes.finish();
    assert!(panes.toggle(0, 1_000.0));
    close(&panes.sizes(1_000.0), &[200.0, 500.0, 300.0]);
}

#[test]
fn the_last_pane_collapses_into_the_one_before_it() {
    let mut panes = Panes::new([
        Pane::new(0.7).min(100.0),
        Pane::new(0.3).min(100.0).collapsible(),
    ]);
    assert!(panes.toggle(1, 1_000.0));
    close(&panes.sizes(1_000.0), &[1_000.0, 0.0]);
    assert!(panes.toggle(1, 1_000.0));
    close(&panes.sizes(1_000.0), &[700.0, 300.0]);
}

#[test]
fn keys_step_and_reach_the_limits() {
    let mut panes = three();
    let mut press = |key| {
        panes.key(0, key, 1_000.0);
        panes.sizes(1_000.0)[0]
    };
    close(&[press(Key::Forward { large: false })], &[210.0]);
    close(&[press(Key::Back { large: true })], &[160.0]);
    close(&[press(Key::Min)], &[100.0]);
    close(&[press(Key::Back { large: false })], &[0.0]);
    close(&[press(Key::Back { large: false })], &[0.0]);
    close(&[press(Key::Forward { large: false })], &[100.0]);
    close(&[press(Key::Max)], &[700.0]);
}

#[test]
fn a_divider_reports_its_range() {
    let panes = three();
    let value = panes.value(0, 1_000.0).unwrap();
    close(&[value.now, value.min, value.max], &[200.0, 0.0, 700.0]);
    assert_eq!(panes.value(2, 1_000.0), None);
}

#[test]
fn a_smaller_window_keeps_minimums_while_there_is_room() {
    close(&three().sizes(450.0), &[100.0, 225.0, 125.0]);
    close(&three().sizes(410.0), &[100.0, 205.0, 105.0]);
    close(&three().sizes(200.0), &[50.0, 100.0, 50.0]);
    close(&three().sizes(0.0), &[0.0, 0.0, 0.0]);
    close(&three().sizes(f32::NAN), &[0.0, 0.0, 0.0]);
}

#[test]
fn bad_shares_stay_usable() {
    let mut panes = Panes::new([Pane::new(f32::NAN), Pane::new(-1.0)]);
    close(&panes.sizes(100.0), &[50.0, 50.0]);
    panes.set_shares(&[1.0]);
    close(&panes.sizes(100.0), &[50.0, 50.0]);
    panes.set_shares(&[3.0, 1.0]);
    close(&panes.sizes(100.0), &[75.0, 25.0]);
    assert!(!panes.begin(1, 100.0));
    close(&Panes::new([]).sizes(100.0), &[]);
}

#[test]
fn a_divider_toggles_the_only_pane_beside_it_that_collapses() {
    let mut panes = Panes::new([Pane::new(0.75), Pane::new(0.25).min(100.0).collapsible()]);
    assert!(panes.key(0, Key::Toggle, 1_000.0));
    assert_eq!(panes.sizes(1_000.0), [1_000.0, 0.0]);
    assert!(panes.key(0, Key::Toggle, 1_000.0));
    assert_eq!(panes.sizes(1_000.0), [750.0, 250.0]);
}

#[test]
fn a_larger_window_keeps_maximums_while_there_is_room() {
    let mut panes = three();
    close(&panes.sizes(2_000.0), &[400.0, 1_200.0, 400.0]);
    let side = Panes::new([Pane::new(0.5).max(300.0), Pane::new(0.5).min(200.0)]);
    close(&side.sizes(1_000.0), &[300.0, 700.0]);
    let value = side.value(0, 1_000.0).unwrap();
    close(&[value.now, value.max], &[300.0, 300.0]);
    assert!(panes.toggle(0, 2_000.0));
    close(&panes.sizes(2_000.0), &[0.0, 1_600.0, 400.0]);
    let full = Panes::new([Pane::new(0.5).max(100.0), Pane::new(0.5).max(100.0)]);
    let sizes = full.sizes(1_000.0);
    close(&[sizes.iter().sum()], &[1_000.0]);
}

#[test]
fn a_pane_collapses_past_a_neighbor_at_its_maximum() {
    let limits = || {
        Panes::new([
            Pane::new(0.2).min(100.0).collapsible(),
            Pane::new(0.3).min(100.0).max(350.0),
            Pane::new(0.5).min(100.0),
        ])
    };
    let mut panes = limits();
    assert!(panes.toggle(0, 1_000.0));
    close(&panes.sizes(1_000.0), &[0.0, 350.0, 650.0]);

    let mut panes = limits();
    panes.begin(0, 1_000.0);
    panes.drag(-160.0);
    close(&panes.sizes(1_000.0), &[0.0, 350.0, 650.0]);
}

#[test]
fn arrows_close_and_reopen_the_last_pane() {
    let mut panes = Panes::new([
        Pane::new(0.8).min(100.0),
        Pane::new(0.2).min(200.0).collapsible(),
    ]);
    assert!(panes.key(0, Key::Forward { large: false }, 1_000.0));
    close(&panes.sizes(1_000.0), &[1_000.0, 0.0]);
    assert!(!panes.key(0, Key::Forward { large: false }, 1_000.0));
    assert!(panes.key(0, Key::Back { large: false }, 1_000.0));
    close(&panes.sizes(1_000.0), &[800.0, 200.0]);
}

#[test]
fn a_drag_that_goes_nowhere_keeps_the_shares() {
    let mut panes = Panes::new([Pane::new(0.1).min(200.0), Pane::new(0.9)]);
    panes.begin(0, 1_000.0);
    assert!(!panes.drag(0.0));
    panes.drag(50.0);
    assert!(panes.drag(0.0));
    panes.finish();
    close(panes.shares(), &[0.1, 0.9]);
}

#[test]
fn new_limits_keep_a_drag_and_the_size_to_return_to() {
    let narrow = [Pane::new(0.5).max(600.0).collapsible(), Pane::new(0.5)];
    let mut panes = three();
    panes.limit(&narrow);
    assert_eq!(panes.len(), 2);

    let mut panes = Panes::new([Pane::new(0.3).collapsible(), Pane::new(0.7)]);
    panes.toggle(0, 1_000.0);
    panes.begin(0, 1_000.0);
    panes.limit(&narrow);
    assert_eq!(panes.dragging(), Some(0));
    panes.cancel();
    panes.toggle(0, 1_000.0);
    close(&panes.sizes(1_000.0), &[300.0, 700.0]);
}

#[test]
fn a_pane_collapses_beside_a_collapsed_neighbor() {
    for least in [100.0, 200.0, 250.0] {
        let mut panes = Panes::new([
            Pane::new(0.2).min(150.0).collapsible(),
            Pane::new(0.3).min(least).collapsible(),
            Pane::new(0.5).min(300.0),
        ]);
        panes.toggle(1, 1_000.0);
        let back = Key::Back { large: false };
        assert!(panes.clone().key(0, back, 1_000.0), "{least}");
        assert!(panes.toggle(0, 1_000.0));
        close(&panes.sizes(1_000.0), &[0.0, 0.0, 1_000.0]);
        assert!(!panes.key(0, back, 1_000.0));
    }
}

#[test]
fn end_stops_at_the_maximum_and_leaves_the_neighbor_open() {
    let mut panes = Panes::new([
        Pane::new(0.3).max(400.0),
        Pane::new(0.5).min(100.0).collapsible(),
        Pane::new(0.2),
    ]);
    let value = panes.value(0, 1_000.0).map(|value| value.max.round());
    assert_eq!(value, Some(400.0));
    assert!(panes.key(0, Key::Max, 1_000.0));
    close(&panes.sizes(1_000.0), &[400.0, 400.0, 200.0]);
}
