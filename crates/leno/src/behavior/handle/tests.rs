use super::Handle;
use crate::Reason;

#[test]
fn opening_from_another_trigger_while_open_switches_and_swaps_the_payload() {
    let mut handle: Handle<&str, &str> = Handle::new();
    handle.register("ada", "Ada Lovelace");
    handle.register("grace", "Grace Hopper");
    let opened = handle.open("ada", Reason::TriggerPress);
    assert!(opened.is_some_and(|c| c.open && !c.switch));
    assert_eq!(handle.payload(), Some(&"Ada Lovelace"));
    let switched = handle.open("grace", Reason::TriggerPress);
    assert!(switched.is_some_and(|c| c.open && c.switch));
    assert_eq!(handle.payload(), Some(&"Grace Hopper"));
    assert!(handle.open("grace", Reason::TriggerPress).is_none());
    assert!(handle.open("nobody", Reason::TriggerPress).is_none());
    let closed = handle.close(Reason::EscapeKey);
    assert!(closed.is_some_and(|c| !c.open && c.trigger == Some("grace")));
    assert_eq!(
        handle.payload(),
        Some(&"Grace Hopper"),
        "the closing popup keeps its content"
    );
}
