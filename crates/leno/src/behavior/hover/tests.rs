use super::{Delays, Effect, Hover, Input, Part, Seen};
use crate::Ms;
use crate::{Reason, Side};

const POPOVER: Delays = Delays {
    open: Ms(300),
    close: Ms(0),
};
const NOTHING: [Effect; 0] = [];

type Case<'a> = (&'a str, &'a [(Input, Ms)], &'a [Effect]);
const TRIGGER: [f32; 4] = [100.0, 100.0, 80.0, 24.0];
const POPUP: [f32; 4] = [60.0, 132.0, 240.0, 160.0];

fn seen(open: bool, reason: Reason) -> Seen {
    Seen {
        open,
        reason,
        instant: false,
        side: Side::Bottom,
        trigger: TRIGGER,
        popup: POPUP,
    }
}

fn closed() -> Seen {
    seen(false, Reason::None)
}

fn hovered() -> Seen {
    seen(true, Reason::TriggerHover)
}

#[test]
fn it_opens_once_the_pointer_rests_and_small_moves_do_not_restart_the_wait() {
    let mut hover = Hover::new(POPOVER).safe();
    hover.on(Input::Move([110.0, 110.0]), Ms(0), closed());
    hover.on(Input::Enter(Part::Trigger), Ms(0), closed());
    hover.on(Input::Move([111.0, 110.5]), Ms(200), closed());
    assert_eq!(
        hover.wake_at(),
        Some(Ms(300)),
        "a move under 2 pt keeps the wait"
    );
    hover.on(Input::Move([120.0, 110.0]), Ms(250), closed());
    assert_eq!(
        hover.wake_at(),
        Some(Ms(550)),
        "a real move starts it again"
    );
    assert_eq!(hover.on(Input::Wake, Ms(300), closed()), NOTHING);
    assert_eq!(hover.on(Input::Wake, Ms(550), closed()), [Effect::Open]);
}

#[test]
fn leaving_before_the_rest_opens_nothing() {
    let mut hover = Hover::new(POPOVER).safe();
    hover.on(Input::Enter(Part::Trigger), Ms(0), closed());
    hover.on(Input::Leave(Part::Trigger), Ms(100), closed());
    assert_eq!(hover.wake_at(), None);
    assert_eq!(hover.on(Input::Wake, Ms(300), closed()), NOTHING);
}

#[test]
fn a_press_opened_popup_ignores_the_pointer_leaving() {
    let mut hover = Hover::new(POPOVER).safe();
    let pressed = seen(true, Reason::TriggerPress);
    hover.on(Input::Move([110.0, 110.0]), Ms(0), pressed);
    hover.on(Input::Enter(Part::Trigger), Ms(0), pressed);
    hover.on(Input::Move([10.0, 10.0]), Ms(100), pressed);
    assert_eq!(
        hover.on(Input::Leave(Part::Trigger), Ms(100), pressed),
        NOTHING
    );
    assert!(!hover.tracking());
}

#[test]
fn a_press_soon_after_a_hover_open_is_patient() {
    let mut hover = Hover::new(POPOVER).safe();
    hover.on(Input::Move([110.0, 110.0]), Ms(0), closed());
    hover.on(Input::Enter(Part::Trigger), Ms(0), closed());
    hover.on(Input::Wake, Ms(300), closed());
    assert!(hover.patient(Ms(700)));
    assert!(!hover.patient(Ms(800)));
}

#[test]
fn the_safe_area_keeps_a_hover_open_popup_on_the_way_to_it_and_closes_off_it() {
    let leave_toward = |hover: &mut Hover| {
        hover.on(Input::Move([140.0, 110.0]), Ms(0), closed());
        hover.on(Input::Enter(Part::Trigger), Ms(0), closed());
        hover.on(Input::Wake, Ms(300), closed());
        hover.on(Input::Move([140.0, 123.0]), Ms(1000), hovered());
        hover.on(Input::Leave(Part::Trigger), Ms(1000), hovered())
    };
    let moved = |at: [f32; 2]| (Input::Move(at), Ms(1010));
    let cases: [Case<'_>; 5] = [
        ("across the gap", &[moved([140.0, 128.0])], &[]),
        ("down the triangle, quickly", &[moved([80.0, 130.0])], &[]),
        (
            "resting in the triangle",
            &[moved([80.0, 130.0]), (Input::Wake, Ms(1050))],
            &[Effect::Close],
        ),
        ("off to the side", &[moved([20.0, 124.0])], &[Effect::Close]),
        (
            "back above the trigger",
            &[moved([140.0, 99.0])],
            &[Effect::Close],
        ),
    ];
    for (name, steps, expected) in cases {
        let mut hover = Hover::new(POPOVER).safe();
        assert_eq!(
            leave_toward(&mut hover),
            NOTHING,
            "{name}: leaving toward it"
        );
        assert!(hover.tracking(), "{name}");
        let mut last = Vec::new();
        for (input, now) in steps {
            last = hover.on(*input, *now, hovered());
        }
        assert_eq!(last, expected, "{name}");
    }
    let mut hover = Hover::new(POPOVER).safe();
    leave_toward(&mut hover);
    hover.on(Input::Enter(Part::Popup), Ms(1100), hovered());
    hover.on(Input::Move([200.0, 300.0]), Ms(1200), hovered());
    assert_eq!(
        hover.on(Input::Leave(Part::Popup), Ms(1200), hovered()),
        [Effect::Close],
        "once landed, leaving the popup closes it"
    );
}

#[test]
fn entering_a_trigger_while_open_opens_from_it_at_once() {
    let mut hover = Hover::new(POPOVER).safe();
    hover.on(Input::Move([140.0, 110.0]), Ms(0), hovered());
    assert_eq!(
        hover.on(Input::Enter(Part::Trigger), Ms(0), hovered()),
        [Effect::Open]
    );
    assert_eq!(hover.wake_at(), None);
}

#[test]
fn dismissing_under_the_pointer_requires_a_fresh_entry_before_reopening() {
    let mut hover = Hover::new(POPOVER);
    hover.on(Input::Enter(Part::Trigger), Ms(0), closed());
    assert_eq!(hover.on(Input::Wake, Ms(300), closed()), [Effect::Open]);
    hover.closed();
    hover.on(Input::Move([115.0, 108.0]), Ms(350), closed());
    assert_eq!(hover.wake_at(), None);
    hover.on(Input::Enter(Part::Trigger), Ms(400), closed());
    assert_eq!(hover.wake_at(), Some(Ms(700)));
}

#[test]
fn a_dismissed_popup_can_unmount_without_sending_a_pointer_leave() {
    let mut hover = Hover::new(Delays::default());
    hover.on(Input::Enter(Part::Popup), Ms(0), hovered());
    hover.closed();
    hover.on(Input::Enter(Part::Trigger), Ms(10), closed());
    assert_eq!(
        hover.on(Input::Leave(Part::Trigger), Ms(20), hovered()),
        [Effect::Close]
    );
}
