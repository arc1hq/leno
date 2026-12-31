use super::{Disclosure, Disclosures, Effect, Input};

#[test]
fn a_set_opens_and_closes_its_keys_and_a_single_one_keeps_one_open() {
    let mut many = Disclosures::new();
    assert_eq!(many.on(&"a", Input::Toggle), [Effect::Opened("a")]);
    assert_eq!(many.on(&"b", Input::Open), [Effect::Opened("b")]);
    assert_eq!(many.on(&"b", Input::Open), [], "already open");
    assert_eq!(many.on(&"a", Input::Toggle), [Effect::Closed("a")]);
    assert_eq!(many.open(), ["b"]);

    let mut one = Disclosures::single();
    one.on(&"a", Input::Open);
    assert_eq!(
        one.on(&"b", Input::Toggle),
        [Effect::Closed("a"), Effect::Opened("b")]
    );
    assert_eq!(one.on(&"b", Input::Toggle), [Effect::Closed("b")]);

    let mut flag = Disclosure::default();
    assert!(flag.on(Input::Toggle));
    assert!(!flag.on(Input::Open), "no change");
    assert!(flag.is_open());
}
