use super::{Changed, Input, OPEN_DELAY, Places, Tooltip};
use crate::behavior::group::TIMEOUT;
use crate::{Ms, Reason};

const AWAY: [f32; 2] = [300.0, 300.0];

#[test]
fn once_the_group_times_out_the_next_waits_for_a_rest_again() {
    let mut tip: Tooltip<&str, &str> = Tooltip::new();
    let places = Places::default();
    tip.on(Input::Enter("bold", "Bold"), Ms(0), places);
    tip.on(Input::Wake, OPEN_DELAY, places);
    tip.on(Input::Move(AWAY), Ms(1000), places);
    tip.on(Input::Leave("bold"), Ms(1000), places);
    let soon = tip.on(
        Input::Enter("italic", "Italic"),
        Ms(1000 + TIMEOUT.0 / 2),
        places,
    );
    assert_eq!(soon, Some(Changed { instant: true }));
    tip.on(Input::Move(AWAY), Ms(2000), places);
    tip.on(Input::Leave("italic"), Ms(2000), places);
    let late = Ms(2000 + TIMEOUT.0 * 2);
    assert_eq!(tip.on(Input::Enter("bold", "Bold"), late, places), None);
    assert_eq!(tip.wake_at(), Some(late.after(OPEN_DELAY)));
}

#[test]
fn closing_before_the_rest_ends_cancels_the_pending_open() {
    let mut tip: Tooltip<&str, &str> = Tooltip::new();
    let places = Places::default();
    tip.on(Input::Enter("bold", "Bold"), Ms(0), places);
    assert_eq!(tip.close(Reason::Disabled, Ms(100)), None);
    assert_eq!(tip.wake_at(), None);
    assert_eq!(tip.on(Input::Wake, OPEN_DELAY, places), None);
    tip.on(Input::Leave("bold"), Ms(700), places);
    tip.on(Input::Enter("bold", "Bold"), Ms(800), places);
    assert_eq!(tip.wake_at(), Some(Ms(800).after(OPEN_DELAY)));
}
