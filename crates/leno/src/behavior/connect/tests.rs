use super::*;
use crate::behavior::viewport::{Input as ViewInput, Viewport};

const PORTS: [(char, Rect); 4] = [
    ('a', [5.0, 5.0, 10.0, 10.0]),
    ('b', [55.0, 5.0, 10.0, 10.0]),
    ('c', [5.0, 55.0, 10.0, 10.0]),
    ('d', [15.0, 5.0, 10.0, 10.0]),
];

const ACCEPTS: fn(&char, &char) -> bool = |_, target| *target != 'd';

#[test]
fn keyboard_moves_from_the_current_port_and_never_targets_the_source() {
    let mut connect = Connect::default();
    assert_eq!(
        connect.start('a', Start::Keyboard, &PORTS, ACCEPTS),
        Effect::Start('a')
    );
    assert_eq!(connect.role(&'a'), Some(Role::Source));
    assert_eq!(connect.role(&'d'), None);
    assert_eq!(connect.role(&'c'), Some(Role::Candidate));
    assert_eq!(connect.on(Input::Enter), Effect::Handled);
    assert_eq!(
        connect.on(Input::Arrow(Direction::Down)),
        Effect::Target('c')
    );
    assert_eq!(connect.on(Input::Arrow(Direction::Left)), Effect::Handled);
    assert_eq!(connect.role(&'c'), Some(Role::Target));
    assert_eq!(
        connect.on(Input::Arrow(Direction::Right)),
        Effect::Target('b')
    );
    assert_eq!(connect.on(Input::Target(Some('a'))), Effect::Pass);
    assert_eq!(
        connect.on(Input::Enter),
        Effect::Commit {
            from: 'a',
            to: 'b',
            reason: Reason::ConnectKey
        }
    );
    assert!(!connect.active());
}

#[test]
fn no_keyboard_target_prevents_start_and_escape_or_tab_lets_go() {
    let mut connect = Connect::default();
    assert_eq!(
        connect.start('a', Start::Keyboard, &PORTS, |_, _| false),
        Effect::Pass
    );
    for cancel in [Input::Escape, Input::Tab] {
        connect.start('a', Start::Keyboard, &PORTS, ACCEPTS);
        connect.on(Input::Target(Some('c')));
        assert_eq!(
            connect.on(cancel),
            Effect::Cancel {
                from: 'a',
                announce: true
            }
        );
        assert_eq!(connect.on(Input::Space), Effect::Pass);
    }
}

#[test]
fn snapping_uses_screen_distance_and_the_world_can_be_zoomed() {
    let mut view = Viewport::new([0.0, 0.0, 200.0, 200.0]);
    view.on(ViewInput::ZoomTo {
        zoom: 2.0,
        at: Some([0.0; 2]),
    });
    let mut connect = Connect::default().radius(12.0);
    let start = Start::Pointer {
        id: 7,
        at: [10.0; 2],
    };
    connect.start('a', start, &PORTS, ACCEPTS);
    assert_eq!(connect.start('c', start, &PORTS, ACCEPTS), Effect::Pass);
    assert_eq!(
        connect.on(Input::Move {
            id: 8,
            at: [60.0, 10.0]
        }),
        Effect::Pass
    );
    connect.on(Input::Move {
        id: 7,
        at: [47.0, 10.0],
    });
    assert_eq!(connect.draft().unwrap().to, None);
    connect.on(Input::Move {
        id: 7,
        at: [48.0, 10.0],
    });
    let draft = connect.draft().unwrap();
    assert_eq!(draft.to, Some('b'));
    assert_eq!(draft.point(|p| view.to_canvas(p)), [30.0, 5.0]);
    assert_eq!(connect.on(Input::Up(8)), Effect::Pass);
    assert_eq!(
        connect.on(Input::Up(7)),
        Effect::Commit {
            from: 'a',
            to: 'b',
            reason: Reason::Drag
        }
    );
    assert_eq!(connect.on(Input::Up(7)), Effect::Pass);
}

#[test]
fn dragging_away_or_cancelling_drops_a_snapped_candidate() {
    let mut connect = Connect::default();
    for end in [Input::Cancel(1), Input::Up(1)] {
        connect.start(
            'a',
            Start::Pointer {
                id: 1,
                at: [10.0; 2],
            },
            &PORTS,
            ACCEPTS,
        );
        connect.on(Input::Move {
            id: 1,
            at: [60.0, 10.0],
        });
        if end == Input::Up(1) {
            connect.on(Input::Move {
                id: 1,
                at: [200.0, 10.0],
            });
        }
        assert_eq!(
            connect.on(end),
            Effect::Cancel {
                from: 'a',
                announce: false
            }
        );
        assert!(connect.draft().is_none());
    }
}

#[test]
fn refreshing_the_board_repositions_or_invalidates_a_target_and_can_cancel() {
    let mut connect = Connect::default();
    connect.start('a', Start::Keyboard, &PORTS, ACCEPTS);
    connect.on(Input::Target(Some('b')));
    let mut ports = PORTS;
    ports[1].1[0] = 90.0;
    connect.refresh(&ports, ACCEPTS);
    assert_eq!(connect.draft().unwrap().screen, [95.0, 10.0]);
    connect.refresh(&ports, |_, key| *key == 'c');
    let draft = connect.draft().unwrap();
    assert_eq!(draft.to, None);
    assert_eq!(draft.screen, [10.0, 10.0]);
    assert_eq!(
        connect.refresh(&ports[1..], ACCEPTS),
        Effect::Cancel {
            from: 'a',
            announce: true
        }
    );
}

#[test]
fn a_rejected_connection_finishes_without_reporting_success() {
    let mut connect = Connect::default();
    connect.start('a', Start::Keyboard, &PORTS, ACCEPTS);
    connect.on(Input::Target(Some('b')));
    assert_eq!(
        connect.on_if(Input::Space, |_, to, _| *to != 'b'),
        Effect::Rejected
    );
    assert!(!connect.active());
}

#[test]
fn a_curve_leaves_and_enters_straight_out_of_its_ports() {
    let curve = Curve::between([0.0, 0.0], Side::Right, [200.0, 100.0], Side::Left);
    assert_eq!(curve.leave[1], 0.0);
    assert_eq!(curve.enter[1], 100.0);
    assert!(curve.leave[0] > 30.0 && curve.enter[0] < 170.0);
    assert_eq!(curve.at(0.0), curve.from);
    assert_eq!(curve.at(1.0), curve.to);
    let middle = curve.at(0.5);
    assert!((middle[0] - 100.0).abs() < 0.01 && (middle[1] - 50.0).abs() < 0.01);

    // Close ports still get room to bend.
    let close = Curve::between([0.0, 0.0], Side::Bottom, [4.0, 0.0], Side::Bottom);
    assert_eq!(close.leave, [0.0, 30.0]);
    assert_eq!(close.bounds(), [0.0, 0.0, 4.0, 30.0]);
}

#[test]
fn a_loose_end_faces_its_source_and_a_curve_maps_to_the_screen() {
    let curve = Curve::loose([0.0, 0.0], Side::Top, [0.0, -100.0]);
    assert_eq!(curve.enter, [0.0, -50.0]);
    let doubled = curve.map(|[x, y]| [x * 2.0 + 1.0, y * 2.0]);
    assert_eq!(doubled.to, [1.0, -200.0]);
}
