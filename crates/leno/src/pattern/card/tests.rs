use super::{Card, DELAYS, Input, Place};
use crate::Ms;
use crate::{Reason, Side};

const ADA: [f32; 4] = [100.0, 100.0, 80.0, 20.0];
const GRACE: [f32; 4] = [100.0, 140.0, 80.0, 20.0];
const CARD: [f32; 4] = [190.0, 100.0, 240.0, 160.0];

fn at(trigger: [f32; 4]) -> Place {
    Place {
        side: Side::Right,
        trigger,
        popup: CARD,
    }
}

fn people() -> Card<&'static str, &'static str> {
    let mut card = Card::new();
    card.register("ada", "Ada Lovelace");
    card.register("grace", "Grace Hopper");
    card
}

#[test]
fn moving_to_another_trigger_while_open_switches_at_once_and_leaving_both_closes() {
    let mut card = people();
    card.on(Input::Move([120.0, 110.0]), Ms(0), at(ADA));
    card.on(Input::Enter("ada", DELAYS), Ms(0), at(ADA));
    assert!(!card.on(Input::Wake, Ms(500), at(ADA)), "it waits the rest");
    assert!(card.on(Input::Wake, Ms(600), at(ADA)));
    assert_eq!(card.payload(), Some(&"Ada Lovelace"));

    card.on(Input::Move([120.0, 150.0]), Ms(1000), at(ADA));
    card.on(Input::Leave("ada"), Ms(1000), at(ADA));
    assert!(card.on(Input::Enter("grace", DELAYS), Ms(1000), at(GRACE)));
    assert_eq!(card.active(), Some(&"grace"), "no second wait");
    assert_eq!(card.payload(), Some(&"Grace Hopper"));
    assert!(
        !card.on(Input::Leave("ada"), Ms(1000), at(GRACE)),
        "a late leave from the old trigger changes nothing"
    );

    assert!(card.dismiss(Reason::EscapeKey));
    card.on(Input::Move([123.0, 150.0]), Ms(1500), at(GRACE));
    card.on(Input::Wake, Ms(2500), at(GRACE));
    assert!(
        !card.is_open(),
        "a dismissed card waits for the pointer to leave"
    );
    card.on(Input::Leave("grace"), Ms(2600), at(GRACE));
    card.on(Input::Enter("grace", DELAYS), Ms(2600), at(GRACE));
    assert!(card.on(Input::Wake, Ms(3200), at(GRACE)));

    card.on(Input::Move([20.0, 150.0]), Ms(4000), at(GRACE));
    card.on(Input::Leave("grace"), Ms(4000), at(GRACE));
    assert!(card.is_open(), "the close delay holds it");
    assert!(card.on(Input::Wake, Ms(4300), at(GRACE)));
    assert!(!card.is_open());
    assert_eq!(card.reason(), Reason::TriggerHover);
}

#[test]
fn keyboard_focus_opens_after_the_delay_and_blur_closes_after_the_close_delay() {
    let mut card = people();
    card.on(Input::Focus("ada", DELAYS), Ms(0), at(ADA));
    assert_eq!(card.wake_at(), Some(Ms(600)));
    assert!(card.on(Input::Wake, Ms(600), at(ADA)));
    assert_eq!(card.reason(), Reason::TriggerFocus);
    card.on(Input::Blur("ada"), Ms(1000), at(ADA));
    assert!(!card.on(Input::Wake, Ms(1200), at(ADA)));
    assert!(card.on(Input::Wake, Ms(1300), at(ADA)));
    assert!(!card.is_open());
}

#[test]
fn a_card_that_closed_under_the_pointer_still_closes_on_the_next_blur() {
    let mut card = people();
    card.focus("ada", "Ada Lovelace");
    card.on(Input::EnterCard, Ms(100), at(ADA));
    assert!(card.dismiss(Reason::EscapeKey));

    card.focus("ada", "Ada Lovelace");
    card.on(Input::Blur("ada"), Ms(1000), at(ADA));
    card.on(Input::Wake, Ms(2000), at(ADA));
    assert!(!card.is_open());
}
