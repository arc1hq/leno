use super::{AutoClose, Effect, Hold, Input};
use crate::Ms;

const FULL: Ms = Ms(5000);

#[test]
fn every_hold_pauses_it_and_the_last_one_leaving_resumes_what_was_left() {
    let mut close = AutoClose::new();
    close.on(Input::Start { after: FULL }, Ms(0));
    close.on(Input::Hold(Hold::Hover, true), Ms(2000));
    close.on(Input::Hold(Hold::Focus, true), Ms(2500));
    close.on(Input::Hold(Hold::Hover, false), Ms(3000));
    assert_eq!(close.wake_at(), None, "focus still holds it");
    close.on(Input::Hold(Hold::Focus, false), Ms(10000));
    assert_eq!(close.wake_at(), Some(Ms(13000)), "the 3 s it had left");
    assert_eq!(close.on(Input::Wake, Ms(12999)), []);
    assert_eq!(close.on(Input::Wake, Ms(13000)), [Effect::Close]);
    assert_eq!(close.wake_at(), None, "it closes once");
}

#[test]
fn a_deadline_that_passed_unseen_starts_again_in_full_when_held() {
    let mut close = AutoClose::new();
    close.on(Input::Start { after: FULL }, Ms(0));
    close.on(Input::Hold(Hold::Window, true), Ms(60000));
    close.on(Input::Hold(Hold::Window, false), Ms(61000));
    assert_eq!(close.wake_at(), Some(Ms(66000)));

    close.on(Input::Hold(Hold::Hover, true), Ms(62000));
    close.on(Input::Start { after: FULL }, Ms(63000));
    close.on(Input::Hold(Hold::Hover, false), Ms(64000));
    assert_eq!(
        close.wake_at(),
        Some(Ms(69000)),
        "a start while held waits in full"
    );
}
