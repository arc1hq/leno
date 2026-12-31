use super::{
    Action, Arrow, Axis, Decision, Edge, Effect, Input, Lane, Ms, Options, Patch, Reason, Span,
    Spans, Track, is_span_free, stack_spans,
};

const DAYS: &[Track<'static>] = &[
    Track {
        id: "mon",
        bounds: [0.0, 0.0, 100.0, 1440.0],
    },
    Track {
        id: "tue",
        bounds: [100.0, 0.0, 100.0, 1440.0],
    },
    Track {
        id: "wed",
        bounds: [200.0, 0.0, 100.0, 1440.0],
    },
];

const GRAB: Input<'static> = Input::Grab {
    id: "a",
    edge: None,
    at: [50.0, 550.0],
};
const DRAW: Input<'static> = Input::Draw {
    id: "b",
    track: "mon",
    at: [50.0, 487.0],
};

fn event(track: &str, start: f64, end: f64) -> Span {
    Span::new("a", track, start, end)
}
fn start() -> Span {
    event("mon", 540., 570.)
}
fn calendar() -> Spans {
    Spans::new(
        vec![start()],
        Options {
            max: 1440.,
            step: 15.,
            click_size: Some(60.),
            ..Options::default()
        },
    )
}

fn key(arrow: Arrow, shift: bool) -> Input<'static> {
    Input::Arrow {
        id: "a",
        arrow,
        shift,
    }
}

#[test]
fn lane_counts_follow_overlap_chains_and_restart_at_touching_boundaries() {
    let items = [
        Span::new("c", "mon", 60., 120.),
        Span::new("b", "mon", 30., 90.),
        event("mon", 0., 60.),
        Span::new("d", "mon", 120., 180.),
        Span::new("e", "tue", 30., 60.),
    ];
    let lanes = stack_spans(&items);
    assert_eq!(lanes["a"], Lane { lane: 0, lanes: 2 });
    assert_eq!(lanes["b"], Lane { lane: 1, lanes: 2 });
    assert_eq!(lanes["c"], lanes["a"]);
    assert_eq!(lanes["d"], Lane { lane: 0, lanes: 1 });
    assert_eq!(lanes["e"], lanes["d"]);
    assert!(is_span_free(&items, &items[3]));
    assert!(!is_span_free(&items, &items[0]));
    let rect = calendar().options.layout(&start(), Some(lanes["b"]));
    assert_eq!(rect, [0.5, 0.375, 0.5, 30. / 1440.]);
}

#[test]
fn each_keyboard_move_commits_once_and_focus_follows_the_span() {
    let mut s = calendar();
    let mut commits = 0;
    for (arrow, shift) in [
        (Arrow::Down, false),
        (Arrow::Down, true),
        (Arrow::Up, true),
        (Arrow::Up, true),
        (Arrow::Up, true),
    ] {
        let effects = s.on(key(arrow, shift), DAYS);
        commits += effects
            .iter()
            .filter(|e| matches!(e, Effect::Commit(_)))
            .count();
    }
    assert_eq!(commits, 4);
    assert_eq!(s.spans(), [event("mon", 555., 570.)]);
    let effects = s.on(key(Arrow::Right, false), DAYS);
    assert_eq!(effects.last(), Some(&Effect::Focus("a".into())));
    assert_eq!(s.spans(), [event("tue", 555., 570.)]);
    assert_eq!(s.on(key(Arrow::Left, true), DAYS), []);
    assert_eq!(
        s.on(Input::Delete("a"), DAYS)[0].message("Daily"),
        Some("Deleted Daily.".into())
    );
    assert_eq!(s.spans().len(), 0);
}

#[test]
fn drag_keeps_the_grab_offset_and_commits_only_on_drop() {
    let mut s = calendar();
    s.on(GRAB, DAYS);
    s.on(DRAW, DAYS);
    assert_eq!(s.on(Input::Move([150., 612.]), DAYS), []);
    assert_eq!(s.action("a"), Some(Action::Move));
    assert_eq!(s.spans(), [event("tue", 600., 630.)]);
    let effects = s.on(Input::Release, DAYS);
    let [Effect::Commit(change)] = effects.as_slice() else {
        panic!()
    };
    assert_eq!((change.reason, change.action), (Reason::Drag, Action::Move));
    assert_eq!(s.action("a"), None);
    s.on(
        Input::Grab {
            id: "a",
            edge: Some(Edge::End),
            at: [150., 630.],
        },
        DAYS,
    );
    s.on(Input::Move([150., 640.]), DAYS);
    assert_eq!(s.spans(), [event("tue", 600., 645.)]);
    assert_eq!(s.on_with(Input::Release, DAYS, |_, _| Decision::Reject), []);
    assert_eq!(s.spans(), [event("tue", 600., 630.)]);
}

#[test]
fn controlled_drops_stay_visible_during_followup_moves() {
    let mut s = calendar();
    s.on(GRAB, DAYS);
    s.on(Input::Move([150., 612.]), DAYS);
    s.on_with(Input::Release, DAYS, |_, _| Decision::Await(Ms(1)));
    let first = s.spans().to_vec();
    assert_eq!(s.action("a"), None);
    s.on_with(key(Arrow::Down, false), DAYS, |_, _| Decision::Await(Ms(2)));
    s.sync(first, Ms(500));
    assert_eq!(s.spans(), [event("tue", 615., 645.)]);
    assert_eq!(s.due(), Some(Ms(1500)));
    s.on(GRAB, DAYS);
    s.on(Input::Move([250., 612.]), DAYS);
    s.on(Input::Wake(Ms(1500)), DAYS);
    assert_eq!(s.action("a"), Some(Action::Move));
    s.on(Input::Release, DAYS);
    assert_eq!(s.spans_on("wed").count(), 1);
    assert_eq!(s.due(), None);
}

#[test]
fn a_deleted_span_or_new_collision_invalidates_the_draft() {
    let mut s = calendar();
    s.options.overlap = false;
    let other = Span::new("b", "wed", 600., 660.);
    s.on(GRAB, DAYS);
    s.on(Input::Move([150., 612.]), DAYS);
    s.sync(vec![start(), other.clone()], Ms(0));
    s.on(Input::Release, DAYS);
    let tuesday = event("tue", 600., 630.);
    assert_eq!(s.spans(), [tuesday.clone(), other.clone()]);
    s.on(
        Input::Grab {
            id: "a",
            at: [150., 610.],
            edge: None,
        },
        DAYS,
    );
    s.on(Input::Move([250., 670.]), DAYS);
    assert_eq!(s.spans()[0], event("wed", 660., 690.));
    s.on(Input::Move([250., 650.]), DAYS);
    assert_eq!(s.spans()[0], event("wed", 660., 690.));
    s.sync(vec![tuesday, Span::new("b", "wed", 600., 670.)], Ms(1));
    assert_eq!(s.action("a"), None);
    assert_eq!(s.on(Input::Release, DAYS), []);
    s.on(GRAB, DAYS);
    s.on(Input::Move([50., 510.]), DAYS);
    s.sync(vec![other], Ms(2));
    assert_eq!(s.on(Input::Release, DAYS), []);
    assert_eq!(s.spans().len(), 1);
}

#[test]
fn drawing_reverses_and_clicking_uses_default_size_while_cancel_does_neither() {
    let mut s = calendar();
    s.on(DRAW, DAYS);
    s.on(Input::Move([50., 425.]), DAYS);
    assert_eq!(s.spans()[1], Span::new("b", "mon", 420., 495.));
    s.on(Input::Move([50., 560.]), DAYS);
    s.on(Input::Release, DAYS);
    assert_eq!(s.spans()[1], Span::new("b", "mon", 480., 570.));
    let tap = Input::Draw {
        id: "c",
        track: "mon",
        at: [50., 905.],
    };
    s.on(tap, DAYS);
    assert_eq!(s.on(Input::Cancel, DAYS), []);
    assert_eq!(s.spans().len(), 2);
    s.on(tap, DAYS);
    s.on(Input::Move([51., 906.]), DAYS);
    s.on(Input::Release, DAYS);
    assert_eq!(s.spans()[2], Span::new("c", "mon", 900., 960.));
    s.on(GRAB, DAYS);
    assert_eq!(s.on(Input::Cancel, DAYS), []);
    s.on(
        Input::Grab {
            id: "a",
            edge: Some(Edge::Start),
            at: [50., 540.],
        },
        DAYS,
    );
    s.on(Input::Move([50., 560.]), DAYS);
    assert_eq!(s.spans()[0], event("mon", 555., 570.));
    assert_eq!(s.on(Input::Cancel, DAYS), [Effect::Cancelled(start())]);
    assert_eq!(s.spans()[0], start());
}

#[test]
fn imperative_updates_preserve_the_opposite_edge_and_enforce_size() {
    let mut s = calendar();
    s.options.min_size = Some(30.);
    s.options.max_size = Some(120.);
    for (from, to, expected, action) in [
        (None, Some(600.), event("mon", 540., 600.), Action::Resize),
        (Some(510.), None, event("mon", 510., 600.), Action::Resize),
        (
            Some(600.),
            Some(690.),
            event("mon", 600., 690.),
            Action::Move,
        ),
        (
            Some(540.),
            Some(900.),
            event("mon", 540., 660.),
            Action::Resize,
        ),
        (
            Some(600.),
            Some(615.),
            event("mon", 600., 630.),
            Action::Resize,
        ),
    ] {
        let patch = Patch {
            track: None,
            start: from,
            end: to,
        };
        let effects = s.on(Input::Update { id: "a", patch }, DAYS);
        let [Effect::Commit(change)] = effects.as_slice() else {
            panic!()
        };
        assert_eq!(change.action, action);
        assert_eq!(s.spans(), [expected]);
    }
    s.on(Input::Remove("a"), DAYS);
    assert_eq!(s.spans().len(), 0);
}

#[test]
fn rtl_swaps_horizontal_keys_and_hit_testing_and_disabled_spans_stay_still() {
    let mut s = calendar();
    s.options.axis = Axis::Horizontal;
    s.options.rtl = true;
    s.on(key(Arrow::Left, false), DAYS);
    assert_eq!(s.spans(), [event("mon", 555., 585.)]);
    assert!((s.options.value_at(DAYS[0], [75., 0.]) - 360.).abs() < 0.001);
    let mut locked = start();
    locked.disabled = true;
    s.sync(vec![locked.clone()], Ms(0));
    s.on(key(Arrow::Left, false), DAYS);
    s.on(Input::Delete("a"), DAYS);
    s.on(GRAB, DAYS);
    s.on(Input::Move([150., 612.]), DAYS);
    assert_eq!(s.spans(), [locked]);
}

#[test]
fn fractional_grid_stops_at_touching_edges_without_drift() {
    let bounds = [0., 0., 100., 100.];
    let track = Track { id: "mon", bounds };
    let mut s = Spans::new(
        vec![event("mon", 0., 0.2), Span::new("b", "mon", 0.3, 0.5)],
        Options {
            max: 1.,
            step: 0.1,
            overlap: false,
            ..Options::default()
        },
    );
    s.on(key(Arrow::Down, true), &[track]);
    assert_eq!(s.spans()[0], event("mon", 0., 0.3));
    assert_eq!(s.on(key(Arrow::Down, true), &[track]), [Effect::Handled]);
    assert_eq!(
        s.on_with(key(Arrow::Up, true), &[track], |_, _| Decision::Reject),
        [Effect::Handled]
    );
    assert_eq!(s.spans()[0], event("mon", 0., 0.3));
    assert_eq!(
        s.options.value_at(track, [0., 35.]).to_bits(),
        0.4_f64.to_bits()
    );
}
