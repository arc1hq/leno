use crate::{DEMOS, State, runtime, samples};
use rune::{Key, Runtime};

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

#[test]
fn the_password_shows_on_request_and_hides_again_when_reset() {
    let mut rt = runtime("password-input");
    rt.click("password-reveal");
    rt.frame(0.0);
    assert!(rt.state.inputs.shown);
    assert_eq!(rt.state.inputs.password.text, samples::PASSWORD);
    let input = DEMOS.iter().copied().find(|(id, _)| *id == "input");
    let password = DEMOS
        .iter()
        .copied()
        .find(|(id, _)| *id == "password-input");
    for demo in [input.unwrap(), password.unwrap()] {
        rt.update(move |s, tx| s.configure(demo, false, false, false, 0, tx));
        rt.frame(0.0);
    }
    assert!(!rt.state.inputs.shown);
}

#[test]
fn the_budget_keeps_its_format_and_stops_at_zero() {
    let mut rt = runtime("number-input");
    rt.click("budget-increase");
    rt.frame(0.0);
    assert_eq!(rt.state.inputs.budget.edit().text, "1,300.00");
    rt.click("budget");
    rt.frame(0.0);
    for _ in 0..3 {
        key(&mut rt, Key::PageDown);
    }
    assert_eq!(rt.state.inputs.budget.edit().text, "0.00");
    let decrease = rt.find_by_role("button", "Decrease Budget").unwrap();
    assert!(decrease.disabled);
}

#[test]
fn a_full_code_changes_the_description() {
    let mut rt = runtime("otp-input");
    key(&mut rt, Key::Tab);
    rt.paste("123 456");
    rt.frame(0.0);
    assert_eq!(rt.state.inputs.code.value(), "123456");
    let tree = format!("{:?}", rt.accessibility_tree());
    assert!(tree.contains("Code complete"));
}
