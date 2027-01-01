use crate::{DEMOS, State, runtime, runtime_at_width, samples, uploads::Stage};
use leno_rune_ui::token_input;
use rune::{FileHandle, Key, Runtime};

pub fn keys<const N: usize>(rt: &mut Runtime<State>, keys: [Key; N]) {
    for key in keys {
        rt.key(key.into());
        rt.frame(0.1);
    }
}

fn typed(text: &str) -> Key {
    Key::Text(text.into())
}

pub fn configure(rt: &mut Runtime<State>, disabled: bool, options: u32) {
    rt.update(move |s, tx| {
        let demo = DEMOS.iter().copied().find(|(id, _)| *id == s.demo);
        s.configure(demo.unwrap(), false, false, disabled, options, tx);
    });
    rt.frame(0.1);
}

pub fn wait(rt: &mut Runtime<State>, seconds: u16) {
    for _ in 0..seconds * 10 {
        rt.frame(0.1);
    }
}

#[test]
fn people_are_mentioned_and_a_command_runs_only_at_the_start() {
    let mut rt = runtime("trigger-menu");
    keys(&mut rt, [Key::Tab, typed("/"), typed("m"), Key::Enter]);
    assert_eq!(rt.state.chats.ran, samples::ACTIONS[3].3);
    assert_eq!(rt.state.chats.comment.text, "");
    keys(&mut rt, [typed("@"), typed("gr"), Key::Enter, typed("/")]);
    assert_eq!(rt.state.chats.ran, "");
    assert!(rt.state.chats.comment.text.starts_with("@Grace Hopper"));
    assert!(rt.state.chats.menu.active().is_none());
    keys(&mut rt, [typed(" @")]);
    assert!(rt.state.chats.menu.active().is_some());
    configure(&mut rt, true, 0);
    assert!(rt.state.chats.menu.active().is_none());
}

#[test]
fn people_and_tags_become_tokens() {
    let mut rt = runtime("token-input");
    keys(
        &mut rt,
        [Key::Tab, Key::End, typed("#"), typed("bu"), Key::Enter],
    );
    keys(&mut rt, [typed("@"), typed("ada"), Key::Enter]);
    let stored = token_input::value(&rt.state.chats.filter).encode();
    assert!(stored.starts_with(samples::FILTER));
    assert!(stored.contains("(tag:bug)") && stored.contains("(person:ada)"));
}

/// The chat with its text in focus and no files, which hold a message back.
fn chat(options: u32) -> Runtime<State> {
    let mut rt = runtime("composer");
    configure(&mut rt, false, options);
    rt.update(|s, _| s.chats.files.files.clear());
    rt.frame(0.1);
    rt.click("message-text");
    rt.frame(0.1);
    rt
}

#[test]
fn a_message_is_answered_in_words_until_someone_stops_it() {
    let mut rt = chat(0);
    keys(&mut rt, [typed("Hi "), typed("@"), typed("al"), Key::Enter]);
    assert_eq!(rt.state.chats.messages.len(), 1);
    keys(&mut rt, [Key::Enter]);
    let asked = &rt.state.chats.messages[1];
    assert!(
        asked.0 && asked.1.starts_with("Hi Alan Turing"),
        "{asked:?}"
    );
    assert!(rt.state.chats.answer.is_some());
    wait(&mut rt, 2);
    let begun = rt.state.chats.messages[2].1.clone();
    assert!(!begun.is_empty() && samples::ANSWER.starts_with(&begun));
    rt.click("message-send");
    rt.frame(0.1);
    assert!(rt.state.chats.answer.is_none());
    let stopped = rt.state.chats.messages[2].1.clone();
    wait(&mut rt, 1);
    assert_eq!(rt.state.chats.messages[2].1, stopped);

    keys(&mut rt, [typed("Again"), Key::Enter]);
    wait(&mut rt, 8);
    assert_eq!(rt.state.chats.messages[4].1, samples::ANSWER);
    assert!(rt.state.chats.answer.is_none());
}

#[test]
fn enter_adds_a_line_when_the_option_says_so() {
    let mut rt = chat(1 << 16);
    keys(&mut rt, [typed("One"), Key::Enter, typed("two")]);
    assert_eq!(rt.state.chats.messages.len(), 1);
    assert_eq!(rt.state.chats.composer.edit().text, "One\ntwo");
}

#[test]
fn an_attachment_uploads_and_a_failed_one_is_retried() {
    for width in [640., 264.] {
        let mut rt = runtime_at_width("composer", width);
        wait(&mut rt, 3);
        let stages = |rt: &Runtime<State>| {
            let files = rt.state.chats.files.files.iter();
            files.map(|file| file.stage).collect::<Vec<_>>()
        };
        assert_eq!(stages(&rt), [Stage::Done, Stage::Failed]);
        rt.click("message-files-retry-file-1");
        wait(&mut rt, 4);
        assert_eq!(stages(&rt), [Stage::Done, Stage::Done]);
        let file = |name: &str| FileHandle::from_bytes(name, [0; 8]);
        rt.drop_file_handles(vec![file("a.png"), file("b.exe")], Some((width / 2., 240.)));
        rt.frame(0.1);
        assert_eq!(rt.state.chats.files.files[2].name, "a.png");
        assert!(rt.state.chats.refused.starts_with("b.exe"));
    }
}
