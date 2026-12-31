use super::{DISMISS, Direction, Input, Release, Swipe, Wheel};
use crate::Ms;

const EXTENT: f32 = 400.0;
const PRESSED: Ms = Ms(1000);
const RIGHT: &[Direction] = &[Direction::Right];
const TOAST: &[Direction] = &[Direction::Down, Direction::Right];

enum Hand {
    Drag(&'static [(Ms, f32, f32)], Option<Ms>),
    Fingers(&'static [(Ms, f32, f32)], Option<Ms>),
}

struct Case {
    name: &'static str,
    directions: &'static [Direction],
    extent: Option<f32>,
    hand: Hand,
    release: Option<Ends>,
}

#[derive(Debug, PartialEq)]
enum Ends {
    Dismissed(Direction),
    Back,
}

const DISMISSED: Option<Ends> = Some(Ends::Dismissed(Direction::Right));
const BACK: Option<Ends> = Some(Ends::Back);

const CASES: &[Case] = &[
    Case {
        name: "past half the drawer, slowly",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(2000), 210.0, 0.0)], Some(Ms(3000))),
        release: DISMISSED,
    },
    Case {
        name: "short and slow",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1500), 120.0, 0.0)], Some(Ms(2000))),
        release: BACK,
    },
    Case {
        name: "a flick",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1030), 40.0, 0.0)], Some(Ms(1060))),
        release: DISMISSED,
    },
    Case {
        name: "a flick after holding still",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(
            &[
                (Ms(2000), 10.0, 0.0),
                (Ms(2030), 30.0, 0.0),
                (Ms(2050), 45.0, 0.0),
            ],
            Some(Ms(2060)),
        ),
        release: DISMISSED,
    },
    Case {
        name: "a flick, then held before letting go",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1020), 40.0, 0.0)], Some(Ms(2000))),
        release: BACK,
    },
    Case {
        name: "a twitch",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1000), 6.0, 0.0)], Some(Ms(1001))),
        release: BACK,
    },
    Case {
        name: "the wrong way, fast",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1020), -300.0, 0.0)], Some(Ms(1050))),
        release: BACK,
    },
    Case {
        name: "the other axis locks out the swipe",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(
            &[(Ms(1010), 4.0, 30.0), (Ms(1040), 300.0, 30.0)],
            Some(Ms(1050)),
        ),
        release: BACK,
    },
    Case {
        name: "cancelled past half",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1500), 300.0, 0.0)], None),
        release: BACK,
    },
    Case {
        name: "up from the top",
        directions: &[Direction::Up],
        extent: Some(EXTENT),
        hand: Hand::Drag(&[(Ms(1030), 0.0, -40.0)], Some(Ms(1060))),
        release: Some(Ends::Dismissed(Direction::Up)),
    },
    Case {
        name: "a toast past the distance, locked to the vertical",
        directions: TOAST,
        extent: None,
        hand: Hand::Drag(
            &[(Ms(1100), 1.0, 2.0), (Ms(1500), 3.0, DISMISS + 5.0)],
            Some(Ms(2500)),
        ),
        release: Some(Ends::Dismissed(Direction::Down)),
    },
    Case {
        name: "a toast short of the distance, slowly",
        directions: TOAST,
        extent: None,
        hand: Hand::Drag(&[(Ms(1500), 30.0, 0.0)], Some(Ms(2500))),
        release: BACK,
    },
    Case {
        name: "turning back 10 pt cancels",
        directions: TOAST,
        extent: None,
        hand: Hand::Drag(
            &[(Ms(1500), 60.0, 0.0), (Ms(2000), 48.0, 0.0)],
            Some(Ms(3000)),
        ),
        release: BACK,
    },
    Case {
        name: "going on past the low after turning back dismisses again",
        directions: TOAST,
        extent: None,
        hand: Hand::Drag(
            &[
                (Ms(1500), 60.0, 0.0),
                (Ms(2000), 48.0, 0.0),
                (Ms(2500), 95.0, 0.0),
            ],
            Some(Ms(3500)),
        ),
        release: DISMISSED,
    },
    Case {
        name: "turning back cancels a drawer too",
        directions: RIGHT,
        extent: Some(EXTENT),
        hand: Hand::Drag(
            &[(Ms(1500), 260.0, 0.0), (Ms(2000), 240.0, 0.0)],
            Some(Ms(3000)),
        ),
        release: BACK,
    },
    Case {
        name: "two fingers across, past the distance",
        directions: RIGHT,
        extent: None,
        hand: Hand::Fingers(
            &[
                (Ms(1000), 2.0, 0.0),
                (Ms(1100), 20.0, 1.0),
                (Ms(1400), 30.0, 0.0),
            ],
            Some(Ms(1450)),
        ),
        release: DISMISSED,
    },
    Case {
        name: "two fingers flicked a short way",
        directions: RIGHT,
        extent: None,
        hand: Hand::Fingers(
            &[(Ms(1000), 6.0, 0.0), (Ms(1020), 24.0, 0.0)],
            Some(Ms(1030)),
        ),
        release: DISMISSED,
    },
    Case {
        name: "two fingers scrolling down are no swipe",
        directions: RIGHT,
        extent: None,
        hand: Hand::Fingers(
            &[(Ms(1000), 1.0, 8.0), (Ms(1100), 60.0, 40.0)],
            Some(Ms(1150)),
        ),
        release: BACK,
    },
    Case {
        name: "fingers that stop moving let go at the wake",
        directions: RIGHT,
        extent: None,
        hand: Hand::Fingers(&[(Ms(1000), 2.0, 0.0), (Ms(1100), 60.0, 0.0)], None),
        release: DISMISSED,
    },
];

fn run(case: &Case) -> Option<Release> {
    let swipe = Swipe::new(case.directions);
    let mut swipe = match case.extent {
        Some(extent) => swipe.extent(extent),
        None => swipe,
    };
    match case.hand {
        Hand::Drag(moves, up) => {
            swipe.on(Input::Down { now: PRESSED });
            for &(now, dx, dy) in moves {
                swipe.on(Input::Move { dx, dy, now });
            }
            swipe.on(up.map_or(Input::Cancel, |now| Input::Up { now }))
        }
        Hand::Fingers(moves, ended) => {
            let mut phase = Wheel::Began;
            for &(now, dx, dy) in moves {
                swipe.on(Input::Wheel { dx, dy, phase, now });
                phase = Wheel::Moved;
            }
            if let Some(now) = ended {
                return swipe.on(Input::Wheel {
                    dx: 0.0,
                    dy: 0.0,
                    phase: Wheel::Ended,
                    now,
                });
            }
            let due = swipe.wake_at()?;
            assert_eq!(
                swipe.on(Input::Wake {
                    now: due.before(Ms(1))
                }),
                None
            );
            swipe.on(Input::Wake { now: due })
        }
    }
}

#[test]
fn a_release_dismisses_past_the_threshold_or_on_a_recent_flick_toward_an_allowed_side() {
    for case in CASES {
        let release = run(case).map(|release| match release {
            Release::Dismissed(toward, _) => Ends::Dismissed(toward),
            Release::Back => Ends::Back,
        });
        assert_eq!(release, case.release, "{}", case.name);
    }
}

#[test]
fn the_view_follows_the_allowed_way_and_resists_the_other() {
    let mut swipe = Swipe::new(TOAST);
    swipe.on(Input::Down { now: PRESSED });
    swipe.on(Input::Move {
        dx: 0.0,
        dy: -100.0,
        now: Ms(1100),
    });
    assert_eq!(swipe.offset(), [0.0, -10.0]);
    swipe.on(Input::Move {
        dx: 0.0,
        dy: 30.0,
        now: Ms(1200),
    });
    assert_eq!(swipe.offset(), [0.0, 30.0]);
    swipe.on(Input::Up { now: Ms(1300) });
    assert_eq!(swipe.offset(), [0.0, 0.0], "a release returns to rest");
}
