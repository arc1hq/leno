use super::*;

const TOUCH: Source = Source::Pointer {
    kind: Pointer::Touch,
    id: 7,
};
const MOUSE: Source = Source::Pointer {
    kind: Pointer::Mouse,
    id: 1,
};

fn down(source: Source) -> Input {
    Input::Down {
        source,
        at: [0.0; 2],
    }
}

#[test]
fn a_hold_respects_tolerance_and_owns_the_release() {
    let mut h = Hold {
        interval: Some(Ms(30)),
        ..Hold::default()
    };
    h.on(down(TOUCH), Ms(20));
    assert_eq!(h.wake_at(), Some(Ms(520)));
    assert_eq!(h.on(down(MOUSE), Ms(45)), []);
    assert_eq!(h.on(Input::Up(MOUSE), Ms(60)), []);
    let movement = Input::Move {
        id: 7,
        to: [8.0, 8.0],
        inside: true,
    };
    assert_eq!(
        h.on(movement, Ms(80)),
        [Effect::End {
            source: TOUCH,
            count: 0,
            held: false,
            canceled: true
        }]
    );
    assert_eq!(h.on(Input::Up(TOUCH), Ms(100)), []);
    h.on(down(TOUCH), Ms(200));
    assert_eq!(h.on(Input::Wake, Ms(699)), []);
    assert_eq!(
        h.on(Input::Wake, Ms(700)),
        [Effect::Hold {
            source: TOUCH,
            count: 1
        }]
    );
    assert_eq!(h.on(movement, Ms(710)), []);
    assert_eq!(
        h.on(Input::Wake, Ms(730)),
        [Effect::Hold {
            source: TOUCH,
            count: 2
        }]
    );
    h.on(Input::StopRepeating, Ms(740));
    assert_eq!(h.wake_at(), None);
    assert_eq!(
        h.on(Input::Up(TOUCH), Ms(900)),
        [Effect::End {
            source: TOUCH,
            count: 2,
            held: true,
            canceled: false
        }]
    );
}

#[test]
fn key_repeats_short_presses_and_disable() {
    let mut h = Hold::default();
    let enter = Source::Key('\r');
    h.on(down(enter), Ms(1));
    assert_eq!(h.on(down(enter), Ms(3)), []);
    assert_eq!(
        h.on(Input::Up(enter), Ms(4)).last(),
        Some(&Effect::Click(enter))
    );
    h.on(down(enter), Ms(10));
    h.on(Input::Disabled(true), Ms(11));
    assert_eq!(h.on(Input::Up(enter), Ms(12)), []);
    assert_eq!(h.on(down(TOUCH), Ms(13)), []);
    h.on(Input::Disabled(false), Ms(14));
    h.keys.clear();
    assert_eq!(h.on(down(enter), Ms(15)), []);
}

#[test]
fn repeat_pauses_outside_and_reports_the_number_of_steps() {
    let mut repeat = Hold::repeat();
    assert_eq!(
        repeat.on(down(MOUSE), Ms(0)).last(),
        Some(&Effect::Step {
            source: MOUSE,
            count: 1
        })
    );
    let movement = |inside| Input::Move {
        id: 1,
        to: [40.0, 0.0],
        inside,
    };
    repeat.on(movement(false), Ms(20));
    assert_eq!(repeat.on(Input::Wake, Ms(400)), []);
    assert_eq!(repeat.wake_at(), Some(Ms(460)));
    repeat.on(movement(true), Ms(420));
    assert_eq!(
        repeat.on(Input::Wake, Ms(460)),
        [Effect::Step {
            source: MOUSE,
            count: 2
        }]
    );
    assert_eq!(
        repeat.on(Input::Up(MOUSE), Ms(500)),
        [Effect::End {
            source: MOUSE,
            count: 2,
            held: true,
            canceled: false
        }]
    );
    assert_eq!(repeat.wake_at(), None);
}

#[test]
fn touch_repeat_defers_first_step_until_tap_or_hold() {
    let mut repeat = Hold::repeat();
    assert_eq!(repeat.on(down(TOUCH), Ms(0)), [Effect::Begin(TOUCH)]);
    assert_eq!(
        repeat.on(Input::Cancel, Ms(20)),
        [Effect::End {
            source: TOUCH,
            count: 0,
            held: false,
            canceled: true
        }]
    );
    repeat.on(down(TOUCH), Ms(30));
    assert_eq!(
        repeat.on(Input::Up(TOUCH), Ms(50))[0],
        Effect::Step {
            source: TOUCH,
            count: 1
        }
    );
    repeat.on(down(TOUCH), Ms(60));
    assert_eq!(
        repeat.on(Input::Wake, Ms(460)),
        [Effect::Step {
            source: TOUCH,
            count: 1
        }]
    );
    assert_eq!(repeat.on(Input::Dispose, Ms(480)), []);
    assert_eq!(repeat.wake_at(), None);
    assert_eq!(
        repeat.on(down(Source::Click), Ms(500))[0],
        Effect::Step {
            source: Source::Click,
            count: 1
        }
    );
}

#[test]
fn refused_press_never_arms_a_repeat_timer_or_steps_on_release() {
    let mut h = Hold::repeat();
    assert_eq!(
        h.on_checked(down(MOUSE), Ms(0), |source| source == TOUCH),
        []
    );
    assert_eq!(h.wake_at(), None);
    assert_eq!(h.on(Input::Up(MOUSE), Ms(20)), []);
    assert_eq!(
        h.on_checked(down(TOUCH), Ms(30), |source| source == TOUCH),
        [Effect::Begin(TOUCH)]
    );
}
