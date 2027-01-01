use crate::{DEMOS, State, runtime, runtime_at_width, samples};
use rune::{Key, Runtime};

fn press(rt: &mut Runtime<State>, key: &str) {
    rt.click(key);
    rt.frame(0.1);
}

fn shows(rt: &Runtime<State>, text: &str) -> bool {
    let elements = rt.elements();
    elements.iter().any(|e| e.text.as_deref() == Some(text))
}

fn first_invoice(page: usize) -> String {
    let [(number, ..), ..] = samples::invoices(page);
    number
}

#[test]
fn another_page_brings_other_invoices_wide_and_narrow() {
    for width in [640., 264.] {
        let mut rt = runtime_at_width("pagination", width);
        let page = rt.state.journey.page;
        assert!(shows(&rt, &first_invoice(page)));
        assert_eq!(shows(&rt, "Page 6 of 24"), width < 300.);
        press(&mut rt, "pages-next");
        assert_eq!(rt.state.journey.page, page + 1);
        assert!(shows(&rt, &first_invoice(page + 1)));
        assert!(!shows(&rt, &first_invoice(page)));
    }
    let mut rt = runtime("pagination");
    press(&mut rt, "pages-page-24");
    assert_eq!(rt.state.journey.page, samples::PAGES);
    assert!(rt.find_by_role("button", "Next").unwrap().disabled);
}

#[test]
fn the_steps_and_the_buttons_agree_until_the_workspace_is_ready() {
    for (width, options) in [(640., 0), (640., 1 << 10), (264., 0)] {
        let mut rt = runtime_at_width("stepper", width);
        let demo = DEMOS.iter().copied().find(|(id, _)| *id == "stepper");
        rt.update(move |s, tx| s.configure(demo.unwrap(), false, false, false, options, tx));
        rt.frame(0.1);
        let key = |rt: &Runtime<State>| rt.state.journey.setup.key();
        press(&mut rt, "next");
        press(&mut rt, "next");
        assert_eq!(key(&rt), "link", "a taken link holds up the end");
        press(&mut rt, "setup-name");
        assert_eq!(key(&rt), "name");
        assert!(rt.find_by_role("button", "Back").unwrap().disabled);
        for _ in 0..4 {
            press(&mut rt, "next");
        }
        assert!(rt.state.journey.setup.ready);
        assert!(shows(&rt, "Your workspace is ready."));
        press(&mut rt, "next");
        assert_eq!(key(&rt), "name");
    }
}

#[test]
fn a_parcel_is_confirmed_and_undone_without_losing_focus() {
    let mut rt = runtime("timeline");
    for key in [Key::Tab, Key::Tab] {
        rt.key(key.into());
        rt.frame(0.1);
    }
    for (delivered, time) in [(true, "14:20"), (false, "Expected by 18:00")] {
        rt.key(Key::Enter.into());
        rt.frame(0.1);
        assert_eq!(rt.state.journey.delivered, delivered);
        assert!(shows(&rt, time));
        assert_eq!(rt.presented_focus_key(), Some("confirm"));
    }
}
