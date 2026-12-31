use std::{cell::RefCell, rc::Rc};

use gpui::{
    Bounds, ClipboardItem, Context, Entity, EntityInputHandler, Focusable, Modifiers, MouseButton,
    TestAppContext, Window, div, point, prelude::*, px,
};
use leno_gpui::input::{Editor, Event, Input};

struct Form {
    editor: Entity<Editor>,
    events: Vec<Event>,
    disabled: bool,
    read_only: bool,
}

impl Form {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe(&editor, |form, _, event: &Event, _| {
            form.events.push(*event);
        })
        .detach();
        Self {
            editor,
            events: Vec::new(),
            disabled: false,
            read_only: false,
        }
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(8.)).child(
            Input::new("test", "Name")
                .disabled(self.disabled)
                .read_only(self.read_only)
                .build(&self.editor, window, cx)
                .w(px(120.))
                .h(px(20.)),
        )
    }
}

#[gpui::test]
fn marked_text_is_relative_and_only_commits_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Form::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |form, _| form.editor.clone());
    editor.update_in(cx, |state, window, cx| {
        state.set_text("a🙂b", window, cx);
        state.replace_and_mark_text_in_range(Some(1..3), "é🙂", Some(1..3), window, cx);
        assert_eq!(state.text(), "a🙂b");
        assert_eq!(state.text_length_utf16(window, cx), Some(5));
        assert_eq!(state.marked_text_range(window, cx), Some(1..4));
        assert_eq!(
            state.selected_text_range(false, window, cx).unwrap().range,
            2..4
        );
        let mut adjusted = None;
        assert_eq!(
            state
                .text_for_range(3..34, &mut adjusted, window, cx)
                .as_deref(),
            Some("🙂b")
        );
        assert_eq!(adjusted, Some(2..5));
        state.replace_and_mark_text_in_range(None, "漢", None, window, cx);
        assert_eq!(state.text(), "a🙂b");
        state.unmark_text(window, cx);
        assert_eq!(state.text(), "a漢b");
        assert!(!state.is_composing());
        state.focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    view.read_with(cx, |form, _| {
        assert_eq!(
            form.events,
            [Event::Change, Event::Change, Event::Focus(true)]
        );
    });
    cx.simulate_keystrokes("secondary-z");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "a🙂b"));
}

#[gpui::test]
fn keyboard_selection_deletes_whole_graphemes_and_restores_edits(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Form::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |form, _| form.editor.clone());
    editor.update_in(cx, |state, window, cx| {
        state.set_text("ae\u{301}👩‍💻!", window, cx);
        state.focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("left backspace shift-left");
    editor.update_in(cx, |state, window, cx| {
        assert_eq!(state.text(), "ae\u{301}!");
        let selected = state.selected_text_range(false, window, cx).unwrap();
        assert!(selected.reversed);
        assert_eq!(selected.range, 1..3);
    });
    cx.simulate_keystrokes("secondary-x end secondary-v");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "a!e\u{301}"));
    cx.simulate_keystrokes("secondary-z");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "a!"));
    cx.simulate_keystrokes("secondary-shift-z");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "a!e\u{301}"));
}

#[gpui::test]
fn native_ime_commit_replaces_preedit_and_paste_stays_on_one_line(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Form::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |form, _| form.editor.clone());
    editor.update_in(cx, |state, window, cx| {
        state.replace_and_mark_text_in_range(None, "ni", None, window, cx);
        state.replace_text_in_range(None, "你", window, cx);
        state.paste(
            ClipboardItem::new_string("好\r\nhello\tthere".into()),
            window,
            cx,
        );
        assert_eq!(state.text(), "你好 hello there");
        assert!(!state.is_composing());
    });
    view.read_with(cx, |form, _| {
        assert_eq!(form.events, [Event::Change, Event::Change]);
    });
}

#[gpui::test]
fn read_only_allows_copy_and_disabling_a_focused_editor_blocks_input(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Form::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |form, _| form.editor.clone());
    editor.update_in(cx, |state, window, cx| state.set_text("draft", window, cx));
    view.update(cx, |form, cx| {
        form.read_only = true;
        cx.notify();
    });
    cx.run_until_parked();
    let center = cx.debug_bounds("test").unwrap().center();
    cx.simulate_click(center, Modifiers::default());
    cx.simulate_keystrokes("secondary-a secondary-c delete x enter");
    cx.update(|window, cx| {
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("draft")
        );
        assert!(editor.focus_handle(cx).is_focused(window));
    });
    view.update(cx, |form, cx| {
        form.disabled = true;
        form.read_only = false;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_click(center, Modifiers::default());
    cx.simulate_keystrokes("n");
    cx.update(|window, cx| assert!(!editor.focus_handle(cx).is_focused(window)));
    view.read_with(cx, |form, cx| {
        assert_eq!(form.editor.read(cx).text(), "draft");
        assert_eq!(
            form.events,
            [Event::Change, Event::Focus(true), Event::Focus(false)]
        );
    });
}

#[gpui::test]
fn scroll_exposes_the_caret_and_drag_can_leave_the_field(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Form::new);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |form, _| form.editor.clone());
    let field = cx.debug_bounds("test").unwrap();
    cx.simulate_click(field.center(), Modifiers::default());
    editor.update_in(cx, |state, window, cx| {
        state.set_text("W".repeat(72), window, cx);
    });
    cx.run_until_parked();
    editor.update_in(cx, |state, window, cx| {
        let caret = state
            .bounds_for_range(72..72, Bounds::default(), window, cx)
            .unwrap();
        assert!(caret.left() >= field.left() && caret.right() <= field.right());
        let fragments = state.selection_bounds_for_range(0..72, Bounds::default(), window, cx);
        assert_eq!(fragments.len(), 1);
        assert!(fragments[0].size.width > field.size.width);
        assert_eq!(
            state.character_index_for_point(caret.center(), window, cx),
            Some(72)
        );
    });
    cx.simulate_keystrokes("secondary-a a b c");
    let start = field.left_center() + point(px(1.), px(0.));
    let end = field.right_center() + point(px(50.), px(10.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.simulate_keystrokes("x enter");
    view.read_with(cx, |form, cx| {
        assert_eq!(form.editor.read(cx).text(), "x");
        assert_eq!(form.events.last(), Some(&Event::Submit));
    });
}

struct Secret {
    editor: Entity<Editor>,
    keys: Rc<RefCell<Vec<String>>>,
}

impl Render for Secret {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let keys = self.keys.clone();
        div().p(px(8.)).child(
            Input::new("test", "Password")
                .masked(true)
                .on_key(move |event, _, _| {
                    keys.borrow_mut().push(event.keystroke.key.clone());
                    event.keystroke.key == "up"
                })
                .build(&self.editor, window, cx)
                .w(px(200.))
                .h(px(20.)),
        )
    }
}

fn secret<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Secret>,
    Entity<Editor>,
    &'a mut gpui::VisualTestContext,
) {
    let (view, cx) = cx.add_window_view(|window, cx| Secret {
        editor: cx.new(|cx| Editor::new(text, window, cx)),
        keys: Rc::default(),
    });
    cx.update(|window, _| window.activate_window());
    let editor = view.read_with(cx, |view, _| view.editor.clone());
    editor.update_in(cx, |editor, window, cx| {
        editor.focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    (view, editor, cx)
}

#[gpui::test]
fn hidden_text_keeps_every_character_out_of_reach(cx: &mut TestAppContext) {
    let (_, editor, cx) = secret("né 👩‍👩‍👧 漢字", cx);
    cx.simulate_accessibility_activation();
    cx.update(|window, _| {
        let tree = window.debug_a11y_tree_json().unwrap();
        assert!(tree.contains("PasswordInput"), "{tree}");
        assert!(!tree.contains('漢') && !tree.contains("né"), "{tree}");
    });
    editor.update_in(cx, |editor, window, cx| {
        let length = editor.text_length_utf16(window, cx).unwrap();
        let text = editor
            .text_for_range(0..length, &mut None, window, cx)
            .unwrap();
        assert!(text.chars().all(|c| c == '•'), "{text}");
        assert_eq!(text.encode_utf16().count(), length);
    });
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    cx.simulate_keystrokes("secondary-a secondary-c secondary-x");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("before"));
    cx.simulate_keystrokes("secondary-v");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "before"));
}

#[gpui::test]
fn hidden_text_edits_by_character_and_by_field(cx: &mut TestAppContext) {
    let (_, editor, cx) = secret("né 👩‍👩‍👧 漢", cx);
    cx.simulate_keystrokes("end backspace backspace backspace");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "né "));
    let word = if cx.update(|_, cx| cx.platform_info().is_mac()) {
        "alt-left"
    } else {
        "ctrl-left"
    };
    cx.simulate_keystrokes(word);
    cx.simulate_input("x");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "xné "));
}

#[gpui::test]
fn a_press_on_hidden_text_lands_between_its_bullets(cx: &mut TestAppContext) {
    let (_, editor, cx) = secret("漢👩‍👩‍👧é", cx);
    let bounds = cx.debug_bounds("test").unwrap();
    let edges: Vec<_> = editor.update_in(cx, |editor, window, cx| {
        let mut at = |i| {
            editor
                .bounds_for_range(i..i, bounds, window, cx)
                .unwrap()
                .left()
        };
        [at(0), at(1), at(9), at(10)].into()
    });
    let widths: Vec<_> = edges.windows(2).map(|e| e[1] - e[0]).collect();
    assert!(widths[0] > px(0.));
    assert!(
        widths.iter().all(|w| (*w - widths[0]).abs() < px(0.5)),
        "{widths:?}"
    );
    let middle = point(edges[2], bounds.center().y);
    cx.simulate_click(middle, Modifiers::default());
    cx.simulate_input("x");
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "漢👩‍👩‍👧xé"));
}

#[gpui::test]
fn a_filter_refuses_edits_but_not_compositions(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Form::new);
    let editor = view.read_with(cx, |form, _| form.editor.clone());
    editor.update_in(cx, |editor, window, cx| {
        editor.set_filter(|text| text.bytes().all(|c| c.is_ascii_digit()));
        editor.insert("12", window, cx);
        editor.insert("a", window, cx);
        assert_eq!(editor.text(), "12");
        editor.replace_and_mark_text_in_range(None, "い", None, window, cx);
        assert!(editor.is_composing());
        editor.replace_text_in_range(None, "い", window, cx);
        assert!(!editor.is_composing());
        assert_eq!(editor.text(), "12");
        editor.replace_and_mark_text_in_range(None, "い", None, window, cx);
        editor.replace_text_in_range(None, "3", window, cx);
        assert_eq!(editor.text(), "123");
    });
    cx.run_until_parked();
    view.read_with(cx, |form, _| {
        assert_eq!(form.events, [Event::Change, Event::Change]);
    });
}

#[gpui::test]
fn a_host_sees_keys_first_unless_composing(cx: &mut TestAppContext) {
    let (view, editor, cx) = secret("ab", cx);
    cx.simulate_keystrokes("up left");
    let keys = view.read_with(cx, |view, _| view.keys.clone());
    assert_eq!(*keys.borrow(), ["up", "left"]);
    editor.update_in(cx, |editor, window, cx| {
        editor.replace_and_mark_text_in_range(None, "x", None, window, cx);
    });
    cx.simulate_keystrokes("up");
    assert_eq!(keys.borrow().len(), 2);
}
