use super::support::{click, editor, key, runtime};
use super::{Event, clear, control, textarea};
use rune::{Cx, El, Ime, Key, KeyEvent, KeyPlatform, TextEdit, Tx, col, row};

#[derive(Default)]
struct State {
    edit: TextEdit,
    events: Vec<Event>,
    host_events: Vec<Event>,
}

fn send(s: &mut State, event: Event, _: &mut Tx) {
    s.events.push(event);
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    col()
        .child(control(
            editor(&s.edit).label("Draft"),
            |s| &mut s.edit,
            send,
        ))
        .child(clear(
            row().key("clear").label("Clear").size(60.0, 30.0),
            "edit",
            |s| &mut s.edit,
            send,
        ))
}

#[test]
fn only_committed_text_changes_the_value() {
    let mut rt = runtime(State::default(), view);
    key(&mut rt, Key::Tab);
    rt.ime(Ime::Preedit("ni".into(), None, vec![]));
    rt.frame(0.0);
    assert!(rt.state.edit.is_composing());
    assert_eq!(rt.state.events, [Event::Focus(true)]);
    rt.ime(Ime::Commit("你".into()));
    rt.frame(0.0);
    rt.paste("好");
    rt.frame(0.0);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "你好");
    assert_eq!(
        rt.state.events,
        [
            Event::Focus(true),
            Event::Change,
            Event::Change,
            Event::Submit
        ]
    );
    click(&mut rt, "clear");
    assert_eq!(rt.state.edit.text, "");
    assert_eq!(rt.state.events.last(), Some(&Event::Change));
    assert!(rt.state.edit.focused);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.state.events.last(), Some(&Event::Focus(false)));
}

#[test]
fn read_only_stays_focusable_and_blocks_edits() {
    let mut rt = runtime(State::default(), |s, _| {
        col().child(control(
            editor(&s.edit).label("Draft").read_only(true),
            |s| &mut s.edit,
            send,
        ))
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("x".into()));
    rt.paste("no");
    rt.frame(0.0);
    assert_eq!(rt.state.edit.text, "");
    assert_eq!(rt.state.events, [Event::Focus(true)]);
}

#[test]
fn textarea_inserts_a_newline_on_enter() {
    let mut rt = runtime(State::default(), |s, _| {
        col().child(textarea(
            editor(&s.edit).label("Draft"),
            |s| &mut s.edit,
            send,
        ))
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "\n");
    assert_eq!(rt.state.events, [Event::Focus(true), Event::Change]);
}

#[test]
fn textarea_submits_on_the_primary_shortcut_and_tab_leaves_it() {
    let mut rt = runtime(State::default(), |s, _| {
        col()
            .child(textarea(
                editor(&s.edit).label("Draft"),
                |s| &mut s.edit,
                send,
            ))
            .child(row().key("next").size(60.0, 30.0).focusable(true))
    });
    rt.set_key_platform(KeyPlatform::Linux);
    key(&mut rt, Key::Tab);
    let mut press = KeyEvent::from(Key::Enter);
    press.mods.ctrl = true;
    rt.key(press);
    rt.frame(0.0);
    assert_eq!(rt.state.edit.text, "");
    assert_eq!(rt.state.events, [Event::Focus(true), Event::Submit]);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.state.edit.text, "");
    assert_eq!(rt.presented_focus_key(), Some("next"));
}

#[test]
fn binding_keeps_host_editor_notifications() {
    let mut rt = runtime(State::default(), |s, _| {
        let field = editor(&s.edit)
            .label("Draft")
            .on_focus_change(|s: &mut State, focused, _| s.host_events.push(Event::Focus(focused)))
            .on_input_change(|s: &mut State, _| s.host_events.push(Event::Change))
            .on_submit(|s: &mut State, _| s.host_events.push(Event::Submit));
        control(field, |s| &mut s.edit, send)
    });
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("a".into()));
    key(&mut rt, Key::Enter);
    assert_eq!(
        rt.state.host_events,
        [Event::Focus(true), Event::Change, Event::Submit]
    );
    assert_eq!(rt.state.events, rt.state.host_events);
}
