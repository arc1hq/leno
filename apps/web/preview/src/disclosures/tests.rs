use crate::{State, runtime, samples};
use rune::{Key, Runtime};

const FRAME: f64 = 1. / 60.;

fn bottom(rt: &Runtime<State>, key: &str) -> f32 {
    let [_, y, _, h] = rt.presented(key).unwrap().0;
    y + h
}

#[test]
fn recovery_codes_close_and_open_over_several_frames() {
    let mut rt = runtime("collapsible");
    let full = bottom(&rt, "recovery-region");
    let closed = bottom(&rt, "recovery");
    rt.click("recovery");
    rt.frame(0.);
    assert!(rt.state.disclosures.recovery, "the change waits for a poll");
    rt.frame(FRAME);
    assert!(!rt.state.disclosures.recovery);
    rt.frame(FRAME);
    let mid = bottom(&rt, "recovery-region");
    assert!(closed < mid && mid < full, "{closed} {mid} {full}");
    rt.settle_all();
    rt.frame(1.);
    assert!((bottom(&rt, "recovery-region") - closed).abs() < 0.6);
    rt.key(Key::Enter.into());
    rt.frame(0.);
    rt.frame(FRAME);
    rt.frame(FRAME);
    assert!(rt.state.disclosures.recovery);
    let mid = bottom(&rt, "recovery-region");
    assert!(closed < mid && mid < full, "{closed} {mid} {full}");
}

#[test]
fn one_question_is_open_at_a_time_and_the_first_row_stays_still() {
    let mut rt = runtime("accordion");
    let [trial, seats, export] = samples::QUESTIONS.map(|(key, ..)| key);
    let top = rt.presented(trial).unwrap().0;
    assert!(rt.state.disclosures.questions.is_open(trial));
    rt.click(export);
    rt.frame(0.);
    for _ in 0..90 {
        rt.frame(FRAME);
        assert_eq!(rt.presented(trial).unwrap().0, top);
    }
    let open = [trial, seats, export].map(|key| rt.state.disclosures.questions.is_open(key));
    assert_eq!(open, [false, false, true]);
}

#[test]
fn disabling_a_demo_cancels_its_queued_change() {
    let mut rt = runtime("collapsible");
    rt.click("recovery");
    rt.update(|s, tx| s.configure((s.demo, s.render), false, false, true, 0, tx));
    rt.frame(FRAME);
    rt.click("recovery");
    rt.frame(0.);
    rt.frame(FRAME);
    assert!(rt.state.disclosures.recovery);
}
