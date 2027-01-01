use super::UndoStack;
use crate::Ms;

fn typed(steps: &[(&'static str, &str, u64)]) -> UndoStack<String> {
    let mut stack = UndoStack::default();
    for (group, state, at) in steps {
        stack.record_in(group, (*state).to_owned(), Ms(*at));
    }
    stack
}

fn undo(stack: &mut UndoStack<String>) -> Option<&str> {
    stack.undo().map(String::as_str)
}

#[test]
fn typing_without_a_pause_is_one_step() {
    let mut stack = typed(&[("type", "a", 0), ("type", "ab", 400), ("type", "abc", 800)]);
    assert_eq!(undo(&mut stack), Some(""));
    assert!(!stack.can_undo());
    assert_eq!(stack.redo().map(String::as_str), Some("abc"));
}

#[test]
fn a_pause_another_group_and_a_seal_each_start_a_step() {
    let mut stack = typed(&[("type", "a", 0), ("type", "ab", 500), ("delete", "a", 510)]);
    stack.seal();
    stack.record_in("delete", String::new(), Ms(520));
    for state in ["a", "ab", "a", ""] {
        assert_eq!(undo(&mut stack), Some(state));
    }
    assert_eq!(undo(&mut stack), None);
}

#[test]
fn an_edit_without_a_group_stands_alone() {
    let mut stack = typed(&[("type", "a", 0)]);
    stack.record("a@x".to_owned());
    stack.record_in("type", "a@xy".to_owned(), Ms(10));
    assert_eq!(undo(&mut stack), Some("a@x"));
    assert_eq!(undo(&mut stack), Some("a"));
}

#[test]
fn a_new_edit_drops_what_was_undone_and_never_joins_across_an_undo() {
    let mut stack = typed(&[("type", "a", 0), ("delete", "", 10)]);
    stack.undo();
    stack.record_in("delete", "b".to_owned(), Ms(20));
    assert!(!stack.can_redo());
    assert_eq!(undo(&mut stack), Some("a"));
}

#[test]
fn the_limit_drops_the_oldest_steps() {
    let mut stack = UndoStack::new(0).limit(2);
    for state in 1..=5 {
        stack.record(state);
    }
    assert_eq!(stack.undo(), Some(&4));
    assert_eq!(stack.undo(), Some(&3));
    assert_eq!(stack.undo(), None);

    let mut none = UndoStack::new(0).limit(0);
    none.record(1);
    assert_eq!(none.undo(), None);
    assert_eq!(none.current(), &1);
}

#[test]
fn an_update_reaches_every_state_and_a_reset_forgets_them() {
    let mut stack = UndoStack::new("a".to_owned());
    stack.record("b".to_owned());
    stack.record("c".to_owned());
    stack.undo();
    stack.update(|state| state.make_ascii_uppercase());
    assert_eq!(stack.current(), "B");
    assert_eq!(stack.redo().map(String::as_str), Some("C"));
    stack.undo();
    assert_eq!(undo(&mut stack), Some("A"));
    stack.reset("z".to_owned());
    assert!(!stack.can_undo() && !stack.can_redo());
}
