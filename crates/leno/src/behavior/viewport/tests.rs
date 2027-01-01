use super::*;

fn canvas() -> Viewport {
    Viewport::new([10.0, 20.0, 400.0, 300.0])
}

fn down(id: u64, at: Point) -> Input {
    Input::Down {
        id,
        at,
        middle: false,
        over_item: false,
    }
}

#[test]
fn transform_accounts_for_the_surface_origin_in_both_directions() {
    let mut view = canvas();
    view.on(Input::Set(Transform {
        offset: [50.0, 20.0],
        zoom: 2.0,
    }));
    assert_eq!(view.to_canvas([160.0, 140.0]), [50.0; 2]);
    assert_eq!(view.to_screen([50.0; 2]), [160.0, 140.0]);
    assert_eq!(
        view.rect_of([160.0, 140.0, 8.0, 12.0]),
        [50.0, 50.0, 4.0, 6.0]
    );
    assert_eq!(view.visible(), [-25.0, -10.0, 200.0, 150.0]);
}

#[test]
fn anchored_zoom_is_bounded_and_controlled() {
    let mut view = canvas();
    assert!(!view.set_limits(0.0, 3.0));
    assert!(view.set_limits(0.5, 3.0));
    let at = Some([110.0, 120.0]);
    view.on(Input::ZoomTo { zoom: 5.0, at });
    let before = view.transform();
    assert_eq!(
        before,
        Transform {
            zoom: 3.0,
            offset: [-200.0; 2]
        }
    );
    let reset = Input::Key { key: '0', at };
    assert_eq!(
        view.on_if(reset, |c| c.reason != Reason::ZoomKey),
        Effect::Handled
    );
    assert_eq!(view.transform(), before);
    let Effect::Changed(change) = view.on(reset) else {
        panic!()
    };
    assert_eq!(change.announce_percent(), Some(100.0));
    view.on(Input::ZoomBy { factor: 0.01, at });
    assert_eq!(Some(view.to_screen([100.0; 2])), at);
    assert_eq!(view.on(Input::Key { key: 'a', at }), Effect::Pass);
}

#[test]
fn fit_and_reveal_use_screen_padding_and_center_oversized_items() {
    let mut view = canvas();
    let padding = Padding {
        bottom: 100.0,
        ..Padding::default()
    };
    view.on(Input::Fit(
        [0.0, 0.0, 200.0, 100.0],
        Fit {
            padding,
            max_zoom: 4.0,
        },
    ));
    assert_eq!(
        view.transform(),
        Transform {
            offset: [0.0; 2],
            zoom: 2.0
        }
    );
    let rect = [175.0, 90.0, 50.0, 50.0];
    view.on(Input::Reveal(rect, padding));
    assert_eq!(view.transform().offset, [-50.0, -80.0]);
    assert_eq!(view.on(Input::Reveal(rect, padding)), Effect::Handled);
    view.on(Input::Reveal([0.0, 0.0, 300.0, 200.0], padding));
    assert_eq!(view.transform().offset, [-100.0, -100.0]);
}

#[test]
fn pointer_pinch_tracks_the_original_center_and_rebases_to_one_finger() {
    let mut view = canvas();
    view.on(down(1, [10.0, 20.0]));
    view.on(down(2, [110.0, 20.0]));
    assert_eq!(
        view.on(Input::Move {
            id: 3,
            at: [999.0; 2]
        }),
        Effect::Pass
    );
    view.on(Input::Move {
        id: 2,
        at: [210.0, 20.0],
    });
    assert_eq!(view.to_screen([50.0, 0.0]), [110.0, 20.0]);
    assert_eq!(
        view.transform(),
        Transform {
            zoom: 2.0,
            offset: [0.0; 2]
        }
    );
    view.on(Input::Cancel(1));
    view.on(Input::Move {
        id: 2,
        at: [230.0, 10.0],
    });
    assert_eq!(view.transform().offset, [20.0, -10.0]);
    assert_eq!(
        view.on(Input::Up(2)),
        Effect::Release {
            id: 2,
            suppress_click: true
        }
    );
    assert!(!view.panning());
}

#[test]
fn space_and_middle_button_override_item_presses_but_respect_editors() {
    let mut view = canvas();
    let item = |middle| Input::Down {
        id: 2,
        at: [5.0; 2],
        middle,
        over_item: true,
    };
    assert_eq!(
        view.on(Input::Space {
            held: true,
            claimed: true
        }),
        Effect::Pass
    );
    assert_eq!(view.on(item(false)), Effect::Pass);
    view.on(Input::Space {
        held: true,
        claimed: false,
    });
    assert!(view.panning());
    assert_eq!(view.on(item(false)), Effect::Capture(2));
    view.on(Input::Blur);
    assert!(!view.panning());
    assert_eq!(view.on(item(true)), Effect::Capture(2));
    assert_eq!(
        view.on(Input::Up(2)),
        Effect::Release {
            id: 2,
            suppress_click: false
        }
    );
}

#[test]
fn wheel_units_and_find_scroll_are_mapped_into_screen_coordinates() {
    let mut view = canvas();
    view.on(Input::Wheel {
        delta: [1.0, -2.0],
        unit: Unit::Line,
        zoom: false,
        at: [0.0; 2],
    });
    assert_eq!(view.transform().offset, [-16.0, 32.0]);
    let effect = view.on(Input::Scroll {
        delta: [0.0, 10.0],
        focus: false,
    });
    assert!(matches!(
        effect,
        Effect::Changed(Change {
            reason: Reason::Find,
            ..
        })
    ));
    let at = [110.0, 120.0];
    let anchor = view.to_canvas(at);
    view.on(Input::Wheel {
        delta: [0.0, -1.0],
        unit: Unit::Page,
        zoom: true,
        at,
    });
    assert!((view.transform().zoom - 0.5_f32.exp()).abs() < 0.0001);
    for (a, b) in anchor.into_iter().zip(view.to_canvas(at)) {
        assert!((a - b).abs() < 0.0001);
    }
}

#[test]
fn clamped_zoom_does_not_drift_or_announce_and_keys_use_the_surface_center() {
    let mut view = canvas();
    let center = [210.0, 170.0];
    let before = view.to_canvas(center);
    let key = |key| Input::Key { key, at: None };
    view.on(key('+'));
    assert_eq!(view.to_canvas(center), before);
    view.on(key('_'));
    assert_eq!(view.transform(), Transform::default());
    let at_limit = Transform {
        offset: [0.01, 0.02],
        zoom: 4.0,
    };
    view.on(Input::Set(at_limit));
    assert_eq!(view.on(key('=')), Effect::Handled);
    assert_eq!(view.transform(), at_limit);
}

#[test]
fn a_focus_scroll_or_reveal_is_distinct_from_find_and_respects_resizing() {
    let mut view = canvas();
    view.set_surface([10.0, 20.0, 100.0, 100.0]);
    view.on(Input::reveal([80.0, 15.0, 10.0, 10.0]));
    assert_eq!(view.transform().offset, [-14.0, 9.0]);
    let change = view.on(Input::Scroll {
        delta: [-14.0, 9.0],
        focus: true,
    });
    assert_eq!(
        change,
        Effect::Changed(Change {
            transform: Transform::default(),
            reason: Reason::Focus
        })
    );
}

#[test]
fn an_external_pan_rebases_a_live_pointer_and_an_accidental_tap_stays_a_click() {
    let mut view = canvas();
    view.on(down(1, [40.0, 40.0]));
    view.on(Input::Move {
        id: 1,
        at: [41.0, 41.0],
    });
    assert!(!view.panning());
    assert_eq!(
        view.on(Input::Up(1)),
        Effect::Release {
            id: 1,
            suppress_click: false
        }
    );
    view.on(down(2, [40.0, 40.0]));
    view.on(Input::Pan([100.0, 20.0]));
    view.on(Input::Move {
        id: 2,
        at: [60.0, 50.0],
    });
    assert_eq!(view.transform().offset, [121.0, 31.0]);
    assert!(view.panning());
    assert_eq!(
        view.on(Input::Up(2)),
        Effect::Release {
            id: 2,
            suppress_click: true
        }
    );
}

#[test]
fn arrows_show_what_lies_in_their_direction_and_pages_cover_most_of_the_surface() {
    let mut view = canvas();
    let arrow = |arrow, page| Input::Arrow { arrow, page };
    let Effect::Changed(change) = view.on(arrow(Arrow::Right, false)) else {
        panic!("the view did not move");
    };
    assert_eq!(change.reason, Reason::PanKey);
    assert_eq!(change.transform.offset, [-PAN_STEP, 0.0]);
    assert_eq!(change.announce_percent(), None);
    view.on(arrow(Arrow::Left, false));
    view.on(arrow(Arrow::Up, true));
    assert_eq!(view.transform().offset, [0.0, 270.0]);
}

#[test]
fn a_system_pinch_keeps_the_point_under_it() {
    let mut view = canvas();
    let at = [110.0, 120.0];
    let under = view.to_canvas(at);
    let effect = view.on(Input::Magnify { factor: 2.0, at });
    assert!(matches!(effect, Effect::Changed(change) if change.reason == Reason::Pinch));
    assert_eq!(view.to_canvas(at), under);
    assert_eq!(view.transform().zoom, 2.0);
}

#[test]
fn zooming_under_a_held_pointer_does_not_jump_when_it_moves_on() {
    let mut view = canvas();
    view.on(down(1, [110.0, 120.0]));
    assert!(view.held());
    view.on(Input::Move {
        id: 1,
        at: [120.0, 120.0],
    });
    view.on(Input::Magnify {
        factor: 2.0,
        at: [120.0, 120.0],
    });
    let offset = view.transform().offset;
    view.on(Input::Move {
        id: 1,
        at: [121.0, 120.0],
    });
    assert_eq!(view.transform().offset, [offset[0] + 1.0, offset[1]]);
    view.on(Input::Up(1));
    assert!(!view.held());
}
