use crate::{State, runtime};
use leno_rune_ui::swipe_actions::{Side, button_key, more_key};
use rune::{Key, Runtime};

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(0.2);
    }
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn keys(rt: &mut Runtime<State>, keys: &[Key]) {
    for key in keys {
        rt.key(key.clone().into());
        settle(rt);
    }
}

fn order(rt: &Runtime<State>) -> Vec<&str> {
    let tasks = rt.state.moves.tasks.items.iter();
    tasks.map(|task| task.key.as_str()).collect()
}

#[test]
fn tasks_move_in_a_list_and_in_a_grid() {
    let mut rt = runtime("sortable");
    rt.update(|_, tx| tx.focus("tasks-items", true));
    rt.frame(0.1);
    let space = || Key::Text(" ".into());
    keys(&mut rt, &[space(), Key::Down, Key::Enter]);
    assert_eq!(order(&rt), ["draft", "outline", "photos", "publish"]);
    rt.update(|s, _| s.moves.tasks.choose("grid"));
    rt.frame(0.1);
    keys(&mut rt, &[Key::Home, space(), Key::Down, Key::Enter]);
    assert_eq!(order(&rt), ["outline", "photos", "draft", "publish"]);
}

#[test]
fn a_disabled_task_is_not_picked_up() {
    let mut rt = runtime("sortable");
    rt.update(|_, tx| tx.focus("tasks-items", true));
    rt.frame(0.1);
    let space = || Key::Text(" ".into());
    keys(&mut rt, &[Key::End, space(), Key::Home, Key::Enter]);
    assert_eq!(order(&rt), ["outline", "draft", "photos", "publish"]);
}

#[test]
fn an_archived_message_comes_back_to_its_place() {
    let mut rt = runtime("swipe-actions");
    let names = |rt: &Runtime<State>| -> Vec<_> {
        let messages = rt.state.moves.mail.messages.iter();
        messages.map(|message| message.key).collect()
    };
    let before = names(&rt);
    click(&mut rt, &more_key("inbox", "invoice"));
    click(
        &mut rt,
        &button_key("inbox", "invoice", Side::End, "archive"),
    );
    assert_eq!(names(&rt), ["lunch", "photos", "keys"]);
    click(&mut rt, "toast-#1-action");
    assert_eq!(names(&rt), before);
}

#[test]
fn a_read_message_stays_in_the_list() {
    let mut rt = runtime("swipe-actions");
    keys(&mut rt, &[Key::Tab, Key::Right, Key::Enter]);
    let message = &rt.state.moves.mail.messages[0];
    assert!(!message.unread);
    assert!(rt.state.feedback.toasts.is_empty());
}
