use super::{Bar, Edges, Thumb};

fn near(found: f32, expected: f32) {
    assert!((found - expected).abs() < 1e-3, "{found}, not {expected}");
}

#[test]
fn the_thumb_covers_the_visible_share_and_reaches_both_ends() {
    let bar = Bar::new(100.0, 400.0).track(80.0);
    assert_eq!(bar.reach(), 300.0);
    for (offset, start) in [
        (0.0, 0.0),
        (150.0, 30.0),
        (300.0, 60.0),
        (-40.0, 0.0),
        (900.0, 60.0),
    ] {
        assert_eq!(
            bar.thumb(offset),
            Some(Thumb {
                start,
                length: 20.0
            })
        );
    }
}

#[test]
fn content_that_fits_needs_no_bar() {
    for content in [0.0, 60.0, 100.0, 100.4] {
        let bar = Bar::new(100.0, content);
        assert_eq!(bar.thumb(0.0), None);
        assert_eq!(bar.edges(0.0), Edges::default());
        assert_eq!(bar.page(0.0, 90.0), 0.0);
        assert_eq!(bar.drag(0.0, 20.0), 0.0);
    }
}

#[test]
fn a_short_thumb_still_maps_drags_onto_the_whole_content() {
    let bar = Bar::new(100.0, 10_000.0).least(24.0);
    near(bar.thumb(0.0).map_or(0.0, |thumb| thumb.length), 24.0);
    near(bar.drag(0.0, 76.0), 9_900.0);
    near(bar.drag(9_900.0, -38.0), 4_950.0);
    near(bar.drag(0.0, -5.0), 0.0);
}

#[test]
fn a_track_shorter_than_the_least_thumb_cannot_be_dragged() {
    let bar = Bar::new(10.0, 500.0).least(24.0);
    assert_eq!(
        bar.thumb(40.0),
        Some(Thumb {
            start: 0.0,
            length: 10.0
        })
    );
    assert_eq!(bar.drag(40.0, 5.0), 40.0);
}

#[test]
fn presses_beside_the_thumb_page_toward_the_pointer() {
    let bar = Bar::new(100.0, 400.0);
    assert_eq!(bar.page(0.0, 90.0), 90.0);
    assert_eq!(bar.page(0.0, 10.0), 0.0);
    assert_eq!(bar.page(200.0, 1.0), 110.0);
    assert_eq!(bar.page(290.0, 100.0), 300.0);
}

#[test]
fn edges_report_where_content_is_hidden() {
    let bar = Bar::new(100.0, 400.0);
    let edges = |start, end| Edges { start, end };
    assert_eq!(bar.edges(0.0), edges(false, true));
    assert_eq!(bar.edges(150.0), edges(true, true));
    assert_eq!(bar.edges(300.0), edges(true, false));
}
