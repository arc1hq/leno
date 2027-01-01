use super::*;

fn pane(key: u8, parent: Option<u8>) -> Scroller<u8> {
    Scroller {
        key,
        parent,
        bounds: [0.0, 0.0, 300.0, 300.0],
        inset: Inset::default(),
        offset: [0.0; 2],
        limit: [100.0; 2],
    }
}

#[test]
fn delegates_each_saturated_axis_to_the_parent_and_reports_total_travel() {
    let mut flow = AutoScroll::default();
    let mut target = pane(0, Some(1));
    let page = pane(1, None);
    target.offset = [100.0, 70.0];
    flow.update([300.0, 300.0]);
    let first = flow.tick(Some(&0), &[target.clone(), page.clone()]);
    assert_eq!(first[0].by, [0.0, 18.0]);
    assert_eq!(first[1].by, [18.0, 0.0]);
    target.offset[1] = 88.0;
    flow.update([200.0, 330.0]);
    let next = flow.tick(Some(&1), &[target.clone(), page.clone()]);
    assert_eq!(next[0].key, 0);
    assert_eq!(next[0].by, [0.0, 12.0]);
    assert_eq!(next[0].since_start, [0.0, 30.0]);
    flow.stop();
    assert_eq!(flow.tick(Some(&1), &[target, page]), []);
}

#[test]
fn sticky_insets_and_edge_proximity_set_speed() {
    let mut flow = AutoScroll::default();
    let mut target = pane(9, None);
    target.inset.top = 60.0;
    target.offset[1] = 50.0;
    flow.update([150.0, 84.0]);
    assert_eq!(flow.tick(Some(&9), &[target])[0].by, [0.0, -9.0]);
}

#[test]
fn leaving_the_window_keeps_the_target_but_an_unrelated_hit_clears_it() {
    let mut flow = AutoScroll::default();
    let panes = [pane(1, None)];
    flow.update([120.0, 300.0]);
    assert_eq!(flow.tick(Some(&1), &panes).len(), 1);
    flow.update([120.0, 400.0]);
    assert_eq!(flow.tick(None, &panes).len(), 1);
    assert_eq!(flow.tick(Some(&2), &panes), []);
    assert_eq!(flow.tick(None, &panes), []);
}

#[test]
fn reveal_moves_as_little_as_it_can() {
    assert_eq!(reveal(50., 100., [60., 80.]), 50.);
    assert_eq!(reveal(50., 100., [20., 40.]), 20.);
    assert_eq!(reveal(50., 100., [170., 200.]), 100.);
    assert_eq!(reveal(0., 100., [40., 300.]), 40.);
    assert_eq!(reveal(0., 100., [-20., 10.]), 0.);
}
