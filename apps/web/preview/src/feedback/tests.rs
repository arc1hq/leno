use super::samples;
use crate::runtime;
use rune::{Key, KeyEvent};

#[test]
fn advancing_the_upload_passes_through_complete_and_unknown() {
    let mut rt = runtime("progress");
    let mut seen = Vec::new();
    for _ in samples::UPLOADED {
        seen.push(samples::UPLOADED[rt.state.feedback.step]);
        rt.click("advance");
        rt.frame(0.1);
        rt.frame(0.1);
    }
    assert_eq!(seen, samples::UPLOADED);
    assert_eq!(rt.state.feedback.step, 0);
}

#[test]
fn saving_settles_one_toast_and_then_it_expires() {
    let mut rt = runtime("toast");
    rt.click("save");
    rt.frame(0.);
    let (id, _) = rt.state.feedback.saving.clone().unwrap();
    assert!(rt.state.feedback.toasts.is_open(&id));
    rt.click("save");
    rt.frame(samples::SAVE_SECONDS + 0.1);
    rt.frame(0.);
    let toast = rt.state.feedback.toasts.get(&id).unwrap();
    assert_eq!(toast.title, "Changes saved");
    assert!(rt.state.feedback.saving.is_none());
    rt.frame(5.1);
    rt.frame(0.);
    assert!(!rt.state.feedback.toasts.is_open(&id));
}

#[test]
fn undo_closes_the_archived_toast() {
    let mut rt = runtime("toast");
    rt.click("archive");
    rt.frame(0.);
    assert!(rt.find("toast-#1-action").is_some());
    rt.click("toast-#1-action");
    rt.frame(0.);
    assert!(!rt.state.feedback.toasts.is_open("#1"));
}

#[test]
fn the_volume_and_price_sliders_move_from_the_keyboard() {
    let mut rt = runtime("slider");
    let press = |rt: &mut rune::Runtime<_>, key| {
        rt.key(KeyEvent::from(key));
        rt.frame(0.);
    };
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.fields.volume.values, [45.]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::End);
    assert_eq!(rt.state.fields.price.values, [90., 500.]);
}
