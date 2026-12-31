use super::{Effect, Input, Presence, Timing};
use crate::Ms;
use crate::behavior::auto_close::Hold;

const TIMING: Timing = Timing {
    delay: Ms(400),
    at_least: Ms(1000),
    grace: Ms(300),
    exit: Ms(200),
    linger: None,
};

fn shown_at(at: Ms, timing: Timing) -> Presence {
    let mut presence = Presence::new(timing);
    presence.on(Input::Show, at.before(timing.delay));
    presence.on(Input::Wake, at);
    presence
}

#[test]
fn it_comes_after_the_delay_unless_hidden_first() {
    let mut presence = Presence::new(TIMING);
    presence.on(Input::Show, Ms(0));
    assert!(!presence.shown());
    presence.on(Input::Hide, Ms(300));
    assert_eq!(presence.wake_at(), None, "never shown, so nothing leaves");

    presence.on(Input::Show, Ms(1000));
    assert_eq!(presence.on(Input::Wake, Ms(1399)), []);
    assert_eq!(presence.on(Input::Wake, Ms(1400)), [Effect::Entered]);
    assert!(presence.shown());
}

#[test]
fn it_stays_its_minimum_and_its_grace_and_a_show_in_between_keeps_it() {
    let mut presence = shown_at(Ms(1000), TIMING);
    presence.on(Input::Hide, Ms(1100));
    assert_eq!(
        presence.wake_at(),
        Some(Ms(2000)),
        "the minimum outlasts the grace"
    );
    presence.on(Input::Show, Ms(1500));
    presence.on(Input::Hide, Ms(2500));
    assert_eq!(
        presence.wake_at(),
        Some(Ms(2800)),
        "the grace, counted from the hide"
    );
    assert_eq!(presence.on(Input::Wake, Ms(2800)), [Effect::Leaving]);
    assert!(presence.leaving());
    assert_eq!(presence.on(Input::Wake, Ms(3000)), [Effect::Gone]);
    assert!(!presence.mounted());
}

#[test]
fn a_show_during_the_exit_brings_it_back() {
    let mut presence = shown_at(
        Ms(0),
        Timing {
            exit: Ms(500),
            ..Timing::default()
        },
    );
    assert_eq!(presence.on(Input::Hide, Ms(100)), [Effect::Leaving]);
    assert_eq!(presence.on(Input::Show, Ms(300)), [Effect::Entered]);
    assert!(presence.shown());
    assert_eq!(presence.wake_at(), None);
}

#[test]
fn it_lingers_by_itself_and_hover_holds_the_linger() {
    let timing = Timing {
        linger: Some(Ms(1200)),
        ..TIMING
    };
    let mut presence = shown_at(Ms(1000), timing);
    assert_eq!(presence.wake_at(), Some(Ms(2200)));
    presence.on(Input::Hold(Hold::Hover, true), Ms(1700));
    assert_eq!(presence.wake_at(), None);
    presence.on(Input::Hold(Hold::Hover, false), Ms(5000));
    assert_eq!(presence.wake_at(), Some(Ms(5500)), "what was left");
    assert_eq!(presence.on(Input::Wake, Ms(5500)), []);
    assert_eq!(presence.wake_at(), Some(Ms(5800)), "then the grace");
    assert_eq!(presence.on(Input::Wake, Ms(5800)), [Effect::Leaving]);
}

#[test]
fn show_now_skips_what_is_left_of_the_delay() {
    let mut presence = Presence::new(TIMING);
    presence.on(Input::Show, Ms(0));
    assert_eq!(presence.on(Input::ShowNow, Ms(100)), [Effect::Entered]);
    assert_eq!(presence.since(), Some(Ms(100)));
    assert_eq!(presence.on(Input::ShowNow, Ms(200)), []);
}
