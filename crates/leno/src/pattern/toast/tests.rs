use super::{Add, Effect, Focus, Input, Priority, Reason, TIMEOUT, Toasts};
use crate::Ms;

const EXIT: Ms = Ms(500);

fn store() -> Toasts<&'static str> {
    Toasts::new().exit(EXIT)
}

fn named(id: &str, data: &'static str) -> Add<&'static str> {
    Add {
        id: Some(id.to_owned()),
        ..Add::new(data)
    }
}

fn closed(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Closed { id, .. } => Some(id.clone()),
            Effect::WakeAt(_) | Effect::Announce { .. } | Effect::Focus(_) | Effect::Removed(_) => {
                None
            }
        })
        .collect()
}

#[test]
fn timers_pause_together_and_resume_from_what_was_left() {
    let mut toasts = store();
    toasts.add(named("a", "A"), Ms(0));
    toasts.on(Input::Hover(true), Ms(2000));
    toasts.add(named("b", "B"), Ms(3000));
    assert_eq!(toasts.wake_at(), None, "held while expanded");
    toasts.on(Input::Hover(false), Ms(10000));
    assert_eq!(
        toasts.wake_at(),
        Some(Ms(10000).after(TIMEOUT).before(Ms(2000)))
    );
    let effects = toasts.on(Input::Wake, Ms(13000));
    assert_eq!(closed(&effects), ["a"]);
    toasts.on(Input::Wake, Ms(14000));
    toasts.on(Input::Window(false), Ms(14000));
    toasts.on(Input::Window(true), Ms(20000));
    assert_eq!(
        toasts.wake_at(),
        Some(Ms(20000).after(TIMEOUT).before(Ms(4000))),
        "b resumed with the 1 s it had left"
    );
}

#[test]
fn a_timer_that_ran_out_while_the_mac_slept_starts_again_in_full() {
    let mut toasts = store();
    toasts.add(named("a", "A"), Ms(0));
    toasts.on(Input::Window(false), Ms(60000));
    toasts.on(Input::Window(true), Ms(61000));
    assert_eq!(toasts.wake_at(), Some(Ms(61000).after(TIMEOUT)));
}

#[test]
fn past_the_limit_the_oldest_wait_and_come_back_when_a_shown_one_closes() {
    let mut toasts = store();
    for id in ["a", "b", "c", "d"] {
        toasts.add(named(id, id), Ms(0));
    }
    let limited = |t: &Toasts<&str>| -> Vec<String> {
        t.shown()
            .iter()
            .filter(|s| s.limited)
            .map(|s| s.id.to_owned())
            .collect()
    };
    assert_eq!(limited(&toasts), ["a"]);
    toasts.on(Input::Close("c".to_owned(), Reason::ClosePress), Ms(1000));
    assert!(limited(&toasts).is_empty(), "a shows while c still exits");
    assert_eq!(toasts.shown().len(), 4);
}

#[test]
fn a_repeat_updates_in_place_and_a_settle_after_a_dismiss_brings_nothing_back() {
    let mut toasts = store();
    toasts.add(named("copy", "Copied"), Ms(0));
    toasts.add(named("other", "Other"), Ms(1000));
    toasts.add(named("copy", "Copied again"), Ms(3000));
    let shown = toasts.shown();
    assert_eq!(shown.len(), 2);
    assert_eq!(
        (shown[1].id, *shown[1].data),
        ("copy", "Copied again"),
        "in its own place"
    );
    let (id, _) = toasts.add(
        Add {
            loading: true,
            ..Add::new("Saving")
        },
        Ms(4000),
    );
    assert_eq!(
        toasts.wake_at(),
        Some(Ms(1000).after(TIMEOUT)),
        "loading has no timer"
    );
    toasts.on(Input::Close(id.clone(), Reason::ClosePress), Ms(5000));
    toasts.on(
        Input::Settle {
            id: id.clone(),
            data: "Saved",
            timeout: None,
            priority: Priority::Low,
        },
        Ms(6000),
    );
    toasts.on(Input::Wake, Ms(5000).after(EXIT));
    assert!(toasts.get(&id).is_none());
}

#[test]
fn closing_the_focused_toast_hands_focus_to_the_next_older_then_back() {
    let mut toasts = store();
    for id in ["a", "b", "c"] {
        toasts.add(named(id, id), Ms(0));
    }
    let effects = toasts.on(Input::Jump, Ms(1000));
    assert!(effects.contains(&Effect::Focus(Focus::Toast("c".to_owned()))));
    assert!(toasts.expanded());
    let effects = toasts.on(Input::Close("c".to_owned(), Reason::Escape), Ms(1000));
    assert!(effects.contains(&Effect::Focus(Focus::Toast("b".to_owned()))));
    let effects = toasts.on(Input::Close("a".to_owned(), Reason::Imperative), Ms(1000));
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Focus(_))),
        "focus elsewhere stays"
    );
    let effects = toasts.on(Input::Close("b".to_owned(), Reason::Escape), Ms(1000));
    assert!(effects.contains(&Effect::Focus(Focus::Return)));
    assert!(!toasts.expanded());
}
