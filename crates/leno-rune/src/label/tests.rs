use super::Label;
use crate::input::support::{click, editor, key, runtime};
use rune::{Key, TextEdit, col, text};

#[test]
fn press_focuses_the_named_control_without_adding_a_tab_stop() {
    let mut rt = runtime(TextEdit::default(), |s, _| {
        let label = Label {
            key: "title",
            target: "name",
        };
        col()
            .child(label.root(text("Name").size(100.0, 30.0)))
            .child(label.control(editor(s).on_edit(|s: &mut TextEdit| s)))
    });
    let field = rt.find_by_role("textbox", "Name").unwrap();
    assert_eq!(field.key.as_deref(), Some("name"));
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("name"));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.focused);
    click(&mut rt, "title");
    key(&mut rt, Key::Text("A".into()));
    assert_eq!(rt.state.text, "A");
    assert!(rt.find("name").is_some());
}
