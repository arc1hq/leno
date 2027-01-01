use super::{Draft, Press, Refusal, Upload};

fn draft<'a>(text: &'a str, files: &'a [Upload]) -> Draft<'a> {
    Draft {
        text,
        files,
        ..Draft::default()
    }
}

#[test]
fn a_message_needs_text_or_a_file() {
    assert_eq!(draft("", &[]).check(), Err(Refusal::Empty));
    assert_eq!(draft(" \n\t", &[]).check(), Err(Refusal::Empty));
    assert_eq!(draft("hi", &[]).check(), Ok(()));
    assert_eq!(draft("", &[Upload::Done]).check(), Ok(()));
    // A token without words around it.
    assert_eq!(draft("\u{fffc}", &[]).check(), Ok(()));
}

#[test]
fn every_file_has_to_be_there() {
    use Upload::{Done, Failed, Running};
    assert_eq!(
        draft("hi", &[Done, Running]).check(),
        Err(Refusal::Uploading)
    );
    // Waiting would not help.
    assert_eq!(
        draft("hi", &[Running, Failed]).check(),
        Err(Refusal::Failed)
    );
    // The file is the reason, and not the missing text.
    assert_eq!(draft("", &[Running]).check(), Err(Refusal::Uploading));
}

#[test]
fn a_disabled_or_answering_app_takes_nothing() {
    let mut draft = draft("hi", &[]);
    draft.answering = true;
    assert_eq!(draft.check(), Err(Refusal::Answering));
    draft.disabled = true;
    assert_eq!(draft.check(), Err(Refusal::Disabled));
    assert_eq!(draft.press(1), None);
}

#[test]
fn the_button_sends_or_stops() {
    let mut draft = draft("hi", &[]);
    assert_eq!(draft.press(0), Some(Press::Send));
    draft.answering = true;
    assert_eq!(draft.press(0), Some(Press::Stop));
    draft.text = "";
    assert_eq!(draft.press(1), Some(Press::Stop));
    draft.answering = false;
    assert_eq!(draft.press(1), None);
}

#[test]
fn a_double_click_presses_once() {
    let mut draft = draft("hi", &[]);
    assert_eq!(draft.press(1), Some(Press::Send));
    draft.answering = true;
    assert_eq!(draft.press(2), None);
}

#[test]
fn only_what_nobody_can_see_is_explained() {
    assert_eq!(Refusal::Empty.explain(), None);
    assert_eq!(Refusal::Disabled.explain(), None);
    for refusal in [Refusal::Answering, Refusal::Uploading, Refusal::Failed] {
        assert!(refusal.explain().is_some());
    }
}
