#![cfg(test)]

use gpui::{
    AnyElement, Bounds, ClipboardItem, Context, Entity, EntityInputHandler, Focusable, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext,
    Window, black, blue, div, green, point, prelude::*, px, red, size,
};
use leno_gpui::input::{Editor, Event, Input, Token, TokenFace, TokenText};
use std::ops::Range;

const ROW: Pixels = px(20.);
const COLUMN: Pixels = px(6.);
/// The bytes of the character that stands for a token.
const T: usize = 3;

/// Ten columns. The test font advances six pixels per character, so a token is two
/// columns wider than its label.
struct Note {
    editor: Entity<Editor>,
    events: Vec<Event>,
    plain: bool,
    icon: bool,
}

fn mark() -> AnyElement {
    div().size_full().bg(blue()).into_any_element()
}

impl Render for Note {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let icon = self.icon;
        let input = Input::new("note", "Note").colors(red(), green());
        let input = if self.plain {
            input
        } else {
            input.tokens(move |_| TokenFace {
                ink: black(),
                fill: red(),
                radius: px(4.),
                height: px(16.),
                padding: COLUMN,
                icon: icon.then(|| (px(9.), mark())),
            })
        };
        div().size_full().p(px(40.)).child(
            input
                .build(&self.editor, window, cx)
                .text_size(px(10.))
                .line_height(ROW)
                .w(COLUMN * 10. + px(1.))
                .h(ROW * 3.),
        )
    }
}

fn ada() -> Token {
    Token::new("person", "1", "Ada")
}

fn value(pieces: &str) -> TokenText {
    TokenText::decode(&pieces.replace('@', "[@Ada](person:1)"))
}

fn open<'a>(
    value: &TokenText,
    multiline: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Note>, Entity<Editor>, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| {
            let mut editor = if multiline {
                Editor::multiline("", window, cx)
            } else {
                Editor::new("", window, cx)
            };
            editor.set_value(value.clone(), window, cx);
            editor
        });
        editor.focus_handle(cx).focus(window, cx);
        cx.subscribe(&editor, |note: &mut Note, _, event: &Event, _| {
            note.events.push(*event);
        })
        .detach();
        Note {
            editor,
            events: Vec::new(),
            plain: false,
            icon: false,
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |note, _| note.editor.clone());
    (view, editor, cx)
}

fn held(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> String {
    let value = editor.read_with(cx, |editor, _| editor.value());
    value.encode().replace("[@Ada](person:1)", "@")
}

fn selection(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> Range<usize> {
    editor.read_with(cx, |editor, _| editor.selection())
}

fn select(editor: &Entity<Editor>, range: Range<usize>, cx: &mut VisualTestContext) {
    editor.update_in(cx, |editor, window, cx| {
        editor.set_selected_text_range(range, window, cx);
    });
    cx.run_until_parked();
}

/// Column and row of a byte.
fn cell(editor: &Entity<Editor>, index: usize, cx: &mut VisualTestContext) -> (f32, f32) {
    let field = cx.debug_bounds("note").unwrap();
    let at = editor.read_with(cx, |editor, _| editor.bounds_at(index).unwrap());
    let local = at.origin - field.origin;
    (local.x / COLUMN, local.y / ROW)
}

fn click(column: f32, row: f32, count: usize, cx: &mut VisualTestContext) {
    let field = cx.debug_bounds("note").unwrap();
    let position: Point<Pixels> = field.origin + point(COLUMN * column, ROW * (row + 0.5));
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: count,
    });
    cx.run_until_parked();
}

fn quads(color: gpui::Hsla, cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    let field = cx.debug_bounds("note").unwrap();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let painted = window.painted_quads();
        let found = painted
            .iter()
            .filter(|quad| quad.background == color.into());
        let mut found: Vec<_> = found
            .map(|quad| {
                let bounds = quad.bounds.map(|value| px(value.as_f32() / scale));
                Bounds::new(bounds.origin - field.origin, bounds.size)
            })
            .collect();
        // A rounded box may be painted in parts.
        found.dedup();
        found
    })
}

#[gpui::test]
fn the_caret_passes_a_token_in_one_step(cx: &mut TestAppContext) {
    let (_, editor, cx) = open(&value("a @ b"), false, cx);
    cx.simulate_keystrokes("home right right");
    assert_eq!(selection(&editor, cx), 2..2);
    cx.simulate_keystrokes("right");
    assert_eq!(selection(&editor, cx), 2 + T..2 + T);
    assert_eq!(cell(&editor, 2 + T, cx), (7., 0.));
    cx.simulate_keystrokes("shift-left");
    assert_eq!(selection(&editor, cx), 2..2 + T);
    let words = if cx.update(|_, cx| cx.platform_info().is_mac()) {
        "alt-right"
    } else {
        "ctrl-right"
    };
    cx.simulate_keystrokes("home");
    for end in [1, 2 + T, 4 + T] {
        cx.simulate_keystrokes(words);
        assert_eq!(selection(&editor, cx), end..end);
    }
    let back = words.replace("right", "left");
    for start in [3 + T, 2, 0] {
        cx.simulate_keystrokes(&back);
        assert_eq!(selection(&editor, cx), start..start);
    }
}

#[gpui::test]
fn deleting_undo_and_redo_keep_tokens_whole(cx: &mut TestAppContext) {
    let (note, editor, cx) = open(&value("a @"), false, cx);
    cx.simulate_keystrokes("backspace");
    assert_eq!(held(&editor, cx), "a ");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(held(&editor, cx), "a @");
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(held(&editor, cx), "a ");
    cx.simulate_keystrokes("secondary-z home delete delete delete");
    assert_eq!(held(&editor, cx), "");
    // One token for another changes no text, but does change the value.
    editor.update_in(cx, |editor, window, cx| {
        editor.set_value(ada(), window, cx);
    });
    note.update(cx, |note, _| note.events.clear());
    editor.update_in(cx, |editor, window, cx| {
        editor.replace(0..T, Token::new("person", "2", "Bo"), window, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        note.read_with(cx, |note, _| note.events.clone()),
        [Event::Change]
    );
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(held(&editor, cx), "@");
}

#[gpui::test]
fn tokens_copy_and_paste_and_read_as_labels_elsewhere(cx: &mut TestAppContext) {
    let (note, editor, cx) = open(&value("hi @"), false, cx);
    cx.simulate_keystrokes("secondary-a secondary-c end secondary-v");
    assert_eq!(held(&editor, cx), "hi @hi @");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().unwrap().text());
    assert_eq!(copied.as_deref(), Some("hi Ada"));
    cx.simulate_keystrokes("secondary-a secondary-x");
    assert_eq!(held(&editor, cx), "");
    // A field whose tokens have no look takes only the text.
    note.update(cx, |note, cx| {
        note.plain = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(held(&editor, cx), "hi Adahi Ada");
    cx.write_to_clipboard(ClipboardItem::new_string("\u{fffc}x".into()));
    cx.simulate_keystrokes("secondary-a secondary-v");
    assert_eq!(held(&editor, cx), "x");
}

#[gpui::test]
fn the_pointer_lands_beside_a_token_and_a_double_click_selects_it(cx: &mut TestAppContext) {
    let (_, editor, cx) = open(&value("a @ b"), false, cx);
    click(3.2, 0., 1, cx);
    assert_eq!(selection(&editor, cx), 2..2);
    click(6., 0., 1, cx);
    assert_eq!(selection(&editor, cx), 2 + T..2 + T);
    for column in [2.5, 6.5] {
        click(column, 0., 2, cx);
        assert_eq!(selection(&editor, cx), 2..2 + T);
    }
    cx.simulate_keystrokes("x");
    assert_eq!(held(&editor, cx), "a x b");
}

#[gpui::test]
fn a_token_wraps_whole_and_its_box_follows(cx: &mut TestAppContext) {
    let (_, editor, cx) = open(&value("longer @ b"), true, cx);
    // Seven columns of text leave three, and the token needs five.
    assert_eq!(cell(&editor, 7, cx), (0., 1.));
    assert_eq!(cell(&editor, 7 + T, cx), (5., 1.));
    let boxed = Bounds::new(point(px(0.), ROW + px(2.)), size(COLUMN * 5., px(16.)));
    assert_eq!(quads(red(), cx), [boxed]);
    cx.simulate_keystrokes("home");
    assert_eq!(selection(&editor, cx), 7..7);
    cx.simulate_keystrokes("end up");
    assert_eq!(selection(&editor, cx), 7..7);
    cx.simulate_keystrokes("home down");
    assert_eq!(selection(&editor, cx), 7..7);
    select(&editor, 7..8, cx);
    assert_eq!(quads(green(), cx).len(), 1);
}

#[gpui::test]
fn the_arrows_get_past_a_token_longer_than_a_line(cx: &mut TestAppContext) {
    let mut value = TokenText::from("a ");
    value.push_token(Token::new("file", "1", "x".repeat(14)));
    let (_, editor, cx) = open(&value, true, cx);
    assert_eq!(selection(&editor, cx), 2 + T..2 + T);
    for _ in 0..3 {
        cx.simulate_keystrokes("up");
    }
    assert!(selection(&editor, cx).end <= 2);
    for _ in 0..3 {
        cx.simulate_keystrokes("down");
    }
    assert_eq!(selection(&editor, cx), 2 + T..2 + T);
}

#[gpui::test]
fn an_icon_takes_its_room_before_the_label(cx: &mut TestAppContext) {
    let (note, editor, cx) = open(&value("@"), false, cx);
    note.update(cx, |note, cx| {
        note.icon = true;
        cx.notify();
    });
    cx.run_until_parked();
    // Six pixels of padding, nine of icon and three of gap are three columns.
    assert_eq!(cell(&editor, T, cx), (7., 0.));
    let icons = quads(blue(), cx);
    assert_eq!(icons.len(), 1);
    assert_eq!(icons[0].left(), px(6.));
}

#[gpui::test]
fn an_input_method_composes_beside_a_token(cx: &mut TestAppContext) {
    let (_, editor, cx) = open(&value("@b"), false, cx);
    editor.update_in(cx, |editor, window, cx| {
        let text = editor.text_for_range(0..2, &mut None, window, cx);
        assert_eq!(text.as_deref(), Some("\u{fffc}b"));
        editor.replace_and_mark_text_in_range(Some(1..2), "か", Some(1..1), window, cx);
        assert_eq!(editor.value().label(), "Adab");
        editor.replace_text_in_range(None, "か", window, cx);
    });
    assert_eq!(held(&editor, cx), "@か");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(held(&editor, cx), "@b");
}

#[gpui::test]
fn assistive_technology_reads_the_labels(cx: &mut TestAppContext) {
    let (_, _, cx) = open(&value("ask @ now"), true, cx);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    let tree: serde_json::Value = serde_json::from_str(&tree).unwrap();
    let node = &tree["nodes"][tree["gpui_focus"].as_str().unwrap()];
    assert_eq!(node["aria"]["value"], "ask Ada now");
}

#[gpui::test]
fn return_submits_only_where_the_app_asks_for_it(cx: &mut TestAppContext) {
    let (note, editor, cx) = open(&value("@"), true, cx);
    editor.update(cx, |editor, _| editor.set_return_submits(true));
    note.update(cx, |note, _| note.events.clear());
    cx.simulate_keystrokes("enter");
    assert_eq!(held(&editor, cx), "@");
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(held(&editor, cx), "@\n");
    let events = note.read_with(cx, |note, _| note.events.clone());
    assert_eq!(events, [Event::Submit, Event::Change]);
}
