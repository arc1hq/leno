use super::{Effect, InlineEdit, Input, PAUSE};
use crate::util::time::Ms;

enum Step {
    Begin(&'static str),
    At(u64, Input),
}

use Effect::{Save, Wake};
use Step::{At, Begin};

fn typed(text: &str) -> Input {
    Input::Type(text.to_owned())
}

type Case = (
    &'static str,
    InlineEdit,
    Vec<Step>,
    Vec<Effect>,
    Option<&'static str>,
);

fn ending() -> Vec<Case> {
    let plain = InlineEdit::new;
    vec![
        (
            "Return saves a changed draft and ends the edit",
            plain(),
            vec![Begin("Plan"), At(0, typed("Plan v2")), At(0, Input::Return)],
            vec![Save("Plan v2".into())],
            None,
        ),
        (
            "a blur commits by default",
            plain(),
            vec![Begin("Plan"), At(0, typed("Plan v2")), At(0, Input::Blur)],
            vec![Save("Plan v2".into())],
            None,
        ),
        (
            "the blur that follows Return finds nothing to end",
            plain(),
            vec![
                Begin("Plan"),
                At(0, typed("Plan v2")),
                At(0, Input::Return),
                At(0, Input::Blur),
            ],
            vec![],
            None,
        ),
        (
            "typing before the edit begins is not an edit",
            plain(),
            vec![At(0, typed("Plan v2")), At(0, Input::Return)],
            vec![],
            None,
        ),
        (
            "beginning again keeps the draft",
            plain(),
            vec![Begin("Plan"), At(0, typed("Plan v2")), Begin("Other")],
            vec![],
            Some("Plan v2"),
        ),
    ]
}

fn pausing() -> Vec<Case> {
    let saving = || InlineEdit::new().saves_after(PAUSE);
    vec![
        (
            "typing waits for the pause",
            saving(),
            vec![Begin("Plan"), At(100, typed("Plan v2"))],
            vec![Wake(Ms(1_100))],
            Some("Plan v2"),
        ),
        (
            "a tick before the pause ends saves nothing",
            saving(),
            vec![
                Begin("Plan"),
                At(100, typed("Plan v2")),
                At(1_099, Input::Tick),
            ],
            vec![],
            Some("Plan v2"),
        ),
        (
            "the pause ending saves and the edit goes on",
            saving(),
            vec![
                Begin("Plan"),
                At(100, typed("Plan v2")),
                At(1_100, Input::Tick),
            ],
            vec![Save("Plan v2".into())],
            Some("Plan v2"),
        ),
        (
            "typing more starts the pause again",
            saving(),
            vec![
                Begin("Plan"),
                At(100, typed("Plan v")),
                At(600, typed("Plan v2")),
            ],
            vec![Wake(Ms(1_600))],
            Some("Plan v2"),
        ),
        (
            "typing back to the start cancels the wait",
            saving(),
            vec![
                Begin("Plan"),
                At(100, typed("Plan v2")),
                At(200, typed("Plan")),
                At(1_100, Input::Tick),
            ],
            vec![],
            Some("Plan"),
        ),
        (
            "after a save on the pause Return has nothing left to save",
            saving(),
            vec![
                Begin("Plan"),
                At(100, typed("Plan v2")),
                At(1_100, Input::Tick),
                At(1_200, Input::Return),
            ],
            vec![],
            None,
        ),
        (
            "without a pause typing never wakes",
            InlineEdit::new(),
            vec![
                Begin("Plan"),
                At(100, typed("Plan v2")),
                At(5_000, Input::Tick),
            ],
            vec![],
            Some("Plan v2"),
        ),
    ]
}

#[test]
fn an_edit_in_place_commits_cancels_and_saves_on_a_pause() {
    for (name, mut edit, steps, last, draft) in ending().into_iter().chain(pausing()) {
        let mut heard = Vec::new();
        for step in steps {
            heard = match step {
                Begin(value) => {
                    edit.begin(value);
                    Vec::new()
                }
                At(now, input) => edit.on(Ms(now), input),
            };
        }
        assert_eq!(heard, last, "{name}");
        assert_eq!(edit.draft(), draft, "{name}: draft");
    }
}

use super::{Blur, Focus, Key, Reason, Start};

#[test]
fn starting_by_key_selects_or_replaces_and_composition_passes_through() {
    let mut edit = InlineEdit::new();
    let key = |key| Key {
        key,
        ..Key::default()
    };
    assert_eq!(key(" ").start(false), None);
    assert_eq!(key("d").start(true), None);
    assert_eq!(key("Enter").start(false), Some(Start::SelectAll));
    assert_eq!(key("F2").start(false), Some(Start::SelectAll));
    assert_eq!(edit.start("Alpha", Start::SelectAll, true), None);
    assert_eq!(
        edit.start("Alpha", key("東").start(false).unwrap(), false),
        Some(Focus::CaretAtEnd)
    );
    assert_eq!(edit.draft(), Some("東"));
    assert_eq!(edit.base(), Some("Alpha"));
    assert_eq!(edit.start("Beta", Start::SelectAll, false), None);
    let enter = key("Enter");
    assert_eq!(
        Key {
            composing: true,
            ..enter
        }
        .input(false),
        None
    );
    assert_eq!(
        Key {
            key_code: 229,
            ..enter
        }
        .input(false),
        None
    );
    assert_eq!(
        Key {
            shift: true,
            ..enter
        }
        .input(true),
        None
    );
    assert_eq!(
        Key {
            shift: true,
            ..enter
        }
        .input(false),
        Some(Input::Return)
    );
    let cancelled = edit.on_if(Ms(0), key("Escape").input(false).unwrap(), |_, _| panic!());
    assert_eq!(cancelled.focus, Some(Focus::RestoreIfLost));
    assert!(cancelled.finished);
    assert_eq!(cancelled.effects, []);
}

#[test]
fn a_veto_keeps_the_draft_and_tab_only_finishes_after_a_successful_commit() {
    let mut edit = InlineEdit::new().saves_after(PAUSE);
    edit.begin("Alpha");
    edit.on(Ms(1), typed(""));
    let rejected = edit.on_if(Ms(2), Input::Tab, |draft, why| {
        assert_eq!(why, Reason::Tab);
        !draft.is_empty()
    });
    assert!(!rejected.finished);
    assert_eq!(rejected.focus, Some(Focus::Input));
    assert_eq!(edit.draft(), Some(""));
    assert_eq!(edit.base(), Some("Alpha"));
    assert_eq!(edit.on(Ms(2000), Input::Tick), []);
    edit.on(Ms(2001), typed("Beta"));
    let saved = edit.on_if(Ms(2002), Input::Tab, |_, _| true);
    assert_eq!(saved.effects, [Save("Beta".into())]);
    assert_eq!(saved.focus, Some(Focus::RestoreIfLost));
    assert!(saved.finished);
    assert!(!edit.editing());
}

#[test]
fn blur_can_cancel_ignore_or_validate_without_stealing_focus() {
    for policy in [Blur::Cancel, Blur::Ignore, Blur::Commit] {
        let mut edit = InlineEdit::new().on_blur(policy);
        edit.begin("Base");
        edit.on(Ms(0), typed("Draft"));
        let out = edit.on_if(Ms(1), Input::Blur, |_, reason| {
            assert_eq!(policy, Blur::Commit);
            assert_eq!(reason, Reason::Blur);
            false
        });
        assert_eq!(out.focus, None);
        assert_eq!(out.effects, []);
        assert_eq!(out.finished, policy == Blur::Cancel);
        assert_eq!(edit.editing(), policy != Blur::Cancel);
    }
}

#[test]
fn autosave_veto_leaves_the_base_and_unchanged_commits_skip_validation() {
    let mut edit = InlineEdit::new().saves_after(PAUSE);
    edit.begin("Base");
    edit.on(Ms(0), typed("Draft"));
    let out = edit.on_if(PAUSE, Input::Tick, |_, why| {
        assert_eq!(why, Reason::Pause);
        false
    });
    assert_eq!(out, super::Outcome::default());
    assert_eq!(edit.base(), Some("Base"));
    assert_eq!(edit.due(), None);
    edit.on(PAUSE, typed("Base"));
    let done = edit.on_if(PAUSE, Input::Commit, |_, _| panic!());
    assert!(done.finished);
    assert_eq!(done.effects, []);
}

#[test]
fn a_finished_edit_restores_the_origin_or_its_holder_only_if_focus_was_lost() {
    use crate::behavior::focus_recovery::Active;
    let mut edit = InlineEdit::new();
    edit.begin("Base");
    let done = edit.on_if(Ms(0), Input::Tab, |_, _| panic!());
    let resolve = |active, removed| done.restore(active, Some(1), Some(2), |node| *node != removed);
    assert_eq!(resolve(Active::Page, 0), Some(1));
    assert_eq!(resolve(Active::Detached, 1), Some(2));
    assert_eq!(resolve(Active::Elsewhere, 1), None);
}
