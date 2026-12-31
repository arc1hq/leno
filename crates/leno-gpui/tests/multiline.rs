#![cfg(test)]

use gpui::{
    Bounds, ClipboardItem, Context, Entity, EntityInputHandler, FocusHandle, Focusable, Hsla,
    KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, Window, div, green, point,
    prelude::*, px, red, size,
};
use leno_gpui::input::{Editor, Event, Input};
use std::{ops::Range, time::Duration};

const ROW: Pixels = px(20.);
const COLUMN: Pixels = px(6.);

/// Three visible rows of ten columns. The test font advances six pixels per character.
struct Note {
    editor: Entity<Editor>,
    next: FocusHandle,
    events: Vec<Event>,
    wheels: usize,
    disabled: bool,
    read_only: bool,
    width: Pixels,
}

impl Render for Note {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.))
            .on_scroll(cx.listener(|note, _, _, _| note.wheels += 1))
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                    cx.stop_propagation();
                }
            })
            .child(
                Input::new("note", "Note")
                    .placeholder("Optional")
                    .colors(red(), green())
                    .disabled(self.disabled)
                    .read_only(self.read_only)
                    .build(&self.editor, window, cx)
                    .text_size(px(10.))
                    .line_height(ROW)
                    .w(self.width)
                    .h(ROW * 3.),
            )
            .child(div().id("next").size(px(10.)).track_focus(&self.next))
    }
}

fn open<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Note>, Entity<Editor>, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| Editor::multiline(text, window, cx));
        editor.focus_handle(cx).focus(window, cx);
        cx.subscribe(&editor, |note: &mut Note, _, event: &Event, _| {
            note.events.push(*event);
        })
        .detach();
        Note {
            editor,
            next: cx.focus_handle().tab_stop(true),
            events: Vec::new(),
            wheels: 0,
            disabled: false,
            read_only: false,
            width: COLUMN * 10. + px(1.),
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |note, _| note.editor.clone());
    (view, editor, cx)
}

fn text(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |editor, _| editor.text().to_owned())
}

fn selection(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> Range<usize> {
    editor.update_in(cx, |editor, window, cx| {
        editor.selected_text_range(true, window, cx).unwrap().range
    })
}

fn select(editor: &Entity<Editor>, range: Range<usize>, cx: &mut VisualTestContext) {
    editor.update_in(cx, |editor, window, cx| {
        editor.set_selected_text_range(range, window, cx);
    });
    cx.run_until_parked();
}

fn bounds(editor: &Entity<Editor>, index: usize, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    editor.update_in(cx, |editor, window, cx| {
        editor
            .bounds_for_range(index..index, Bounds::default(), window, cx)
            .unwrap()
    })
}

/// Column and row of an index relative to the visible area.
fn cell(editor: &Entity<Editor>, index: usize, cx: &mut VisualTestContext) -> (f32, f32) {
    let field = cx.debug_bounds("note").unwrap();
    let local = bounds(editor, index, cx).origin - field.origin;
    (local.x / COLUMN, local.y / ROW)
}

fn caret(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> (f32, f32) {
    let head = selection(editor, cx).end;
    cell(editor, head, cx)
}

fn at(column: f32, row: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
    let field = cx.debug_bounds("note").unwrap();
    field.origin + point(COLUMN * column, ROW * (row + 0.5))
}

fn quads(color: Hsla, cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    let field = cx.debug_bounds("note").unwrap();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let mut found: Vec<_> = window
            .painted_quads()
            .iter()
            .filter(|quad| quad.background == color.into())
            .map(|quad| {
                let bounds = quad.bounds.map(|value| px(value.as_f32() / scale));
                Bounds::new(bounds.origin - field.origin, bounds.size)
            })
            .collect();
        found.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
        found
    })
}

fn wheel(lines: f32, cx: &mut VisualTestContext) {
    let position = at(2., 1., cx);
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(0., lines)),
        ..ScrollEvent::default()
    });
}

fn is_mac(cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| cx.platform_info().is_mac())
}

#[gpui::test]
fn enter_breaks_the_line_and_a_modified_enter_submits_once(cx: &mut TestAppContext) {
    let (view, editor, cx) = open("", cx);
    cx.simulate_keystrokes("a enter b shift-enter enter");
    assert_eq!(text(&editor, cx), "a\nb\n\n");
    assert_eq!(caret(&editor, cx), (0., 2.));
    view.update(cx, |note, _| note.events.clear());

    cx.simulate_keystrokes("secondary-enter");
    let keystroke = cx.update(|_, cx| {
        Keystroke::parse_with_os("secondary-enter", cx.platform_info().os).unwrap()
    });
    cx.simulate_event(KeyDownEvent {
        keystroke,
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(text(&editor, cx), "a\nb\n\n");
    view.read_with(cx, |note, _| assert_eq!(note.events, [Event::Submit]));

    cx.simulate_keystrokes("tab");
    assert_eq!(text(&editor, cx), "a\nb\n\n");
    cx.update(|window, cx| assert!(view.read(cx).next.is_focused(window)));
}

#[gpui::test]
fn every_line_break_becomes_a_newline(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("a\r\nb\rc\u{2028}d\u{2029}e\tf", cx);
    assert_eq!(text(&editor, cx), "a\nb\nc\nd\ne\tf");
    editor.update_in(cx, |editor, window, cx| {
        editor.set_text("one\r\ntwo", window, cx);
        editor.paste(ClipboardItem::new_string("\r\n\r3".into()), window, cx);
    });
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "one\ntwo\n\n3");
    cx.simulate_keystrokes("secondary-a secondary-c");
    cx.update(|_, cx| {
        let copied = cx.read_from_clipboard().unwrap().text();
        assert_eq!(copied.as_deref(), Some("one\ntwo\n\n3"));
    });
    cx.simulate_keystrokes("secondary-x secondary-v");
    assert_eq!(text(&editor, cx), "one\ntwo\n\n3");
}

#[gpui::test]
fn platform_queries_before_the_next_paint_stay_inside_the_text(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("alpha beta gammas\nend", cx);
    let last = at(9., 2., cx);
    editor.update_in(cx, |editor, window, cx| {
        for text in ["", "é", "漢\n字\n漢\n字\n漢\n字\n漢\n字\n漢\n字"] {
            editor.set_text(text, window, cx);
            let len = editor.text_length_utf16(window, cx).unwrap();
            let index = editor.character_index_for_point(last, window, cx);
            assert!(index.unwrap() <= len);
            let bounds = editor.bounds_for_range(0..len, Bounds::default(), window, cx);
            assert!(bounds.is_some());
        }
    });
}

#[gpui::test]
fn text_wraps_at_the_width_and_rewraps_when_it_changes(cx: &mut TestAppContext) {
    let (view, editor, cx) = open("alpha beta gammas", cx);
    // "alpha " fits with "beta" but the space after it does not.
    assert_eq!(cell(&editor, 5, cx), (5., 0.));
    assert_eq!(cell(&editor, 6, cx), (0., 1.));
    assert_eq!(cell(&editor, 17, cx), (6., 2.));
    view.update(cx, |note, cx| {
        note.width = COLUMN * 40.;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(cell(&editor, 17, cx), (17., 0.));

    editor.update_in(cx, |editor, window, cx| {
        editor.set_text("x".repeat(90), window, cx);
    });
    cx.run_until_parked();
    assert_eq!(caret(&editor, cx).1, 2.);
}

#[gpui::test]
fn vertical_movement_keeps_its_column_across_short_lines(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("12345678\nab\n\n12345678", cx);
    select(&editor, 7..7, cx);
    for index in [11, 12, 20] {
        cx.simulate_keystrokes("down");
        assert_eq!(selection(&editor, cx), index..index);
    }
    for index in [12, 11, 7, 0] {
        cx.simulate_keystrokes("up");
        assert_eq!(selection(&editor, cx), index..index);
    }
    // Horizontal movement starts a new column.
    select(&editor, 7..7, cx);
    cx.simulate_keystrokes("down left down down");
    assert_eq!(selection(&editor, cx), 14..14);
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&editor, cx), 21..21);

    select(&editor, 3..3, cx);
    cx.simulate_keystrokes("shift-down shift-down");
    assert_eq!(selection(&editor, cx), 3..12);
    cx.simulate_keystrokes("shift-up");
    assert_eq!(selection(&editor, cx), 3..11);
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&editor, cx), 0..0);
    select(&editor, 1..10, cx);
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&editor, cx), 12..12);
}

#[gpui::test]
fn line_edges_follow_soft_wraps(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("alpha beta gammas\nend", cx);
    cx.simulate_keystrokes("ctrl-home");
    select(&editor, 8..8, cx);
    cx.simulate_keystrokes("end");
    assert_eq!(selection(&editor, cx), 11..11);
    assert_eq!(caret(&editor, cx), (5., 1.));
    // A second press stays on the same visual line.
    cx.simulate_keystrokes("end");
    assert_eq!(caret(&editor, cx), (5., 1.));
    cx.simulate_keystrokes("home");
    assert_eq!(selection(&editor, cx), 6..6);
    assert_eq!(caret(&editor, cx), (0., 1.));
    cx.simulate_keystrokes("end down");
    assert_eq!(selection(&editor, cx), 16..16);
    assert_eq!(caret(&editor, cx), (5., 2.));
    cx.simulate_keystrokes("up");
    assert_eq!(caret(&editor, cx), (5., 1.));
    cx.simulate_keystrokes("right");
    assert_eq!(selection(&editor, cx), 12..12);
    cx.simulate_keystrokes("left");
    assert_eq!(caret(&editor, cx), (0., 2.));
    cx.simulate_keystrokes("shift-end");
    assert_eq!(selection(&editor, cx), 11..17);

    select(&editor, 8..8, cx);
    if is_mac(cx) {
        cx.simulate_keystrokes("cmd-right");
        assert_eq!(caret(&editor, cx), (5., 1.));
        cx.simulate_keystrokes("cmd-left");
        assert_eq!(selection(&editor, cx), 6..6);
        cx.simulate_keystrokes("shift-cmd-down");
        assert_eq!(selection(&editor, cx), 6..21);
        cx.simulate_keystrokes("cmd-up");
        assert_eq!(selection(&editor, cx), 0..0);
        cx.simulate_keystrokes("cmd-down cmd-backspace");
        assert_eq!(text(&editor, cx), "alpha beta gammas\n");
        cx.simulate_keystrokes("cmd-backspace");
        assert_eq!(text(&editor, cx), "alpha beta gammas");
    }
    cx.simulate_keystrokes("ctrl-home");
    assert_eq!(selection(&editor, cx), 0..0);
    cx.simulate_keystrokes("shift-ctrl-end");
    let len = text(&editor, cx).len();
    assert_eq!(selection(&editor, cx), 0..len);
}

#[gpui::test]
fn the_view_follows_edits_and_pages(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("", cx);
    let lines: Vec<_> = (0..9).map(|line| line.to_string()).collect();
    editor.update_in(cx, |editor, window, cx| {
        editor.set_text(lines.join("\n"), window, cx);
    });
    cx.run_until_parked();
    assert_eq!(caret(&editor, cx), (1., 2.));
    cx.simulate_keystrokes("pageup");
    assert_eq!(selection(&editor, cx), 11..11);
    assert_eq!(caret(&editor, cx), (1., 2.));
    cx.simulate_keystrokes("up up up");
    assert_eq!(caret(&editor, cx), (1., 0.));
    cx.simulate_keystrokes("shift-pageup");
    assert_eq!(selection(&editor, cx), 0..5);
    cx.simulate_keystrokes("pagedown pagedown pagedown pagedown");
    assert_eq!(selection(&editor, cx), 17..17);
    assert_eq!(cell(&editor, 17, cx), (1., 2.));
    cx.simulate_keystrokes("enter");
    assert_eq!(caret(&editor, cx), (0., 2.));
    cx.simulate_keystrokes("ctrl-home delete");
    assert_eq!(cell(&editor, 0, cx), (0., 0.));
}

#[gpui::test]
fn the_wheel_scrolls_without_snapping_back_and_passes_at_the_ends(cx: &mut TestAppContext) {
    let (view, editor, cx) = open("0\n1\n2\n3\n4\n5", cx);
    assert_eq!(cell(&editor, 0, cx), (0., -3.));
    wheel(-1., cx);
    assert_eq!(view.read_with(cx, |note, _| note.wheels), 1);
    wheel(2., cx);
    wheel(2., cx);
    assert_eq!(cell(&editor, 0, cx), (0., 0.));
    assert_eq!(view.read_with(cx, |note, _| note.wheels), 1);
    wheel(2., cx);
    assert_eq!(view.read_with(cx, |note, _| note.wheels), 2);

    // Neither a repaint nor the caret blink returns to the caret.
    view.update(cx, |_, cx| cx.notify());
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert_eq!(cell(&editor, 0, cx), (0., 0.));
    cx.simulate_keystrokes("x");
    assert_eq!(caret(&editor, cx), (2., 2.));

    view.update(cx, |note, cx| {
        note.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    wheel(1., cx);
    assert_eq!(cell(&editor, 0, cx), (0., -2.));

    editor.update_in(cx, |editor, window, cx| editor.set_text("a", window, cx));
    cx.run_until_parked();
    wheel(-1., cx);
    assert_eq!(view.read_with(cx, |note, _| note.wheels), 3);
}

#[gpui::test]
fn dragging_selects_lines_and_keeps_scrolling_past_an_edge(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("00\n11\n22\n33\n44\n55\n66\n77", cx);
    cx.simulate_keystrokes("ctrl-home");
    let start = at(1., 0., cx);
    let inside = at(1., 2., cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(inside, MouseButton::Left, Modifiers::default());
    assert_eq!(selection(&editor, cx), 1..7);
    assert_eq!(cell(&editor, 0, cx), (0., 0.));

    let below = at(1., 3., cx);
    cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::default());
    assert_eq!(selection(&editor, cx), 1..10);
    for _ in 0..8 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }
    assert_eq!(selection(&editor, cx), 1..22);
    assert_eq!(cell(&editor, 0, cx), (0., -5.));
    let above = at(1., -1., cx);
    cx.simulate_mouse_move(above, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(above, MouseButton::Left, Modifiers::default());
    let released = selection(&editor, cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert_eq!(selection(&editor, cx), released);
    assert_eq!(released, 1..13);
}

#[gpui::test]
fn clicks_choose_a_caret_word_or_paragraph(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("alpha beta gammas\n\nend", cx);
    cx.simulate_keystrokes("ctrl-home");
    let mut click = |column, row, click_count| {
        let position = at(column, row, cx);
        cx.simulate_event(MouseDownEvent {
            position,
            click_count,
            button: MouseButton::Left,
            ..MouseDownEvent::default()
        });
        cx.simulate_event(MouseUpEvent {
            position,
            click_count,
            button: MouseButton::Left,
            ..MouseUpEvent::default()
        });
        (selection(&editor, cx), caret(&editor, cx))
    };
    assert_eq!(click(2.2, 1., 1), (8..8, (2., 1.)));
    // Past a wrapped line the caret stays on it.
    assert_eq!(click(9., 1., 1), (11..11, (5., 1.)));
    assert_eq!(click(2.2, 1., 2).0, 6..10);
    assert_eq!(click(2.2, 1., 3).0, 0..17);
    assert_eq!(click(9., 2., 2).0, 11..17);
    // The blank line is now the last visible one after scrolling.
    cx.simulate_keystrokes("ctrl-end");
    let mut click = |column, row, click_count| {
        let position = at(column, row, cx);
        cx.simulate_event(MouseDownEvent {
            position,
            click_count,
            button: MouseButton::Left,
            ..MouseDownEvent::default()
        });
        selection(&editor, cx)
    };
    assert_eq!(click(4., 1., 1), 18..18);
    assert_eq!(click(4., 1., 2), 18..18);
    assert_eq!(click(4., 1., 3), 18..18);
}

#[gpui::test]
fn selection_and_preedit_paint_on_each_visual_line(cx: &mut TestAppContext) {
    let (_, editor, cx) = open("alpha beta\n\nz", cx);
    select(&editor, 2..12, cx);
    let painted = quads(green(), cx);
    let row = |left, columns: f32, row: f32, tail: f32| {
        Bounds::new(
            point(COLUMN * left, ROW * row),
            size(COLUMN * columns + px(tail), ROW),
        )
    };
    assert_eq!(painted, [row(2., 8., 0., 5.), row(0., 0., 1., 5.)]);

    select(&editor, 13..13, cx);
    editor.update_in(cx, |editor, window, cx| {
        editor.replace_and_mark_text_in_range(
            Some(6..10),
            "漢字漢字漢字漢字",
            Some(8..8),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    let (marked, fragments, index) = editor.update_in(cx, |editor, window, cx| {
        let marked = editor.marked_text_range(window, cx).unwrap();
        let caret = editor
            .bounds_for_range(14..14, Bounds::default(), window, cx)
            .unwrap();
        (
            marked.clone(),
            editor.selection_bounds_for_range(marked, Bounds::default(), window, cx),
            editor.character_index_for_point(caret.center(), window, cx),
        )
    });
    assert_eq!(marked, 6..14);
    assert_eq!(index, Some(14));
    assert_eq!(fragments.len(), 2);
    assert_eq!(text(&editor, cx), "alpha beta\n\nz");

    editor.update_in(cx, |editor, window, cx| {
        editor.replace_and_mark_text_in_range(None, &"漢".repeat(14), Some(14..14), window, cx);
    });
    cx.run_until_parked();
    let ink = cx.update(|window, _| window.text_style().color);
    let underlines: Vec<_> = quads(ink, cx)
        .into_iter()
        .filter(|quad| quad.size.height == px(1.))
        .collect();
    assert_eq!(underlines.len(), 2);
    assert_eq!(underlines[0].top() + ROW, underlines[1].top());
    let (first, all) = editor.update_in(cx, |editor, window, cx| {
        let range = editor.marked_text_range(window, cx).unwrap();
        (
            editor.bounds_for_range(range.clone(), Bounds::default(), window, cx),
            editor.selection_bounds_for_range(range, Bounds::default(), window, cx),
        )
    });
    assert_eq!(all.len(), 2);
    assert_eq!(first, Some(all[0]));

    // Keys belong to the input method until the composition ends.
    cx.simulate_keystrokes("up");
    editor.update_in(cx, |editor, window, cx| {
        assert!(editor.is_composing());
        editor.replace_text_in_range(None, "漢\r\n字", window, cx);
    });
    assert_eq!(text(&editor, cx), "alpha 漢\n字\n\nz");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&editor, cx), "alpha beta\n\nz");
}

#[gpui::test]
fn deletion_and_undo_cross_lines(cx: &mut TestAppContext) {
    let (view, editor, cx) = open("ab\ncd", cx);
    select(&editor, 3..3, cx);
    view.update(cx, |note, _| note.events.clear());
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&editor, cx), "abcd");
    cx.simulate_keystrokes("enter delete");
    assert_eq!(text(&editor, cx), "ab\nd");
    cx.simulate_keystrokes("secondary-z secondary-z");
    assert_eq!(text(&editor, cx), "abcd");
    assert_eq!(selection(&editor, cx), 2..2);
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&editor, cx), "ab\ncd");
    assert_eq!(caret(&editor, cx), (0., 1.));
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(text(&editor, cx), "abcd");
    view.read_with(cx, |note, _| assert_eq!(note.events, [Event::Change; 7]));
}

#[gpui::test]
fn read_only_text_moves_and_copies_but_does_not_change(cx: &mut TestAppContext) {
    let (view, editor, cx) = open("ab\ncd", cx);
    view.update(cx, |note, cx| {
        note.read_only = true;
        note.events.clear();
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter x backspace secondary-enter up shift-down secondary-c");
    cx.update(|_, cx| {
        let copied = cx.read_from_clipboard().unwrap().text();
        assert_eq!(copied.as_deref(), Some("\ncd"));
    });
    assert_eq!(text(&editor, cx), "ab\ncd");
    view.read_with(cx, |note, _| assert_eq!(note.events, []));

    view.update(cx, |note, cx| {
        note.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    let position = at(1., 0., cx);
    cx.simulate_click(position, Modifiers::default());
    cx.simulate_keystrokes("x enter");
    assert_eq!(text(&editor, cx), "ab\ncd");
    cx.update(|window, cx| assert!(!editor.focus_handle(cx).is_focused(window)));
}

#[gpui::test]
fn an_unfocused_editor_starts_at_the_top_and_reveals_its_caret_on_focus(cx: &mut TestAppContext) {
    let (view, editor, cx) = open("", cx);
    let next = view.read_with(cx, |note, _| note.next.clone());
    cx.update(|window, cx| next.focus(window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.set_text("0\n1\n2\n3\n4", window, cx);
    });
    cx.run_until_parked();
    assert_eq!(cell(&editor, 0, cx), (0., 0.));
    cx.update(|window, cx| editor.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    assert_eq!(cell(&editor, 9, cx), (1., 2.));
}

#[gpui::test]
fn accessibility_reports_a_multiline_field_and_its_state(cx: &mut TestAppContext) {
    struct Described(Entity<Editor>, bool);
    impl Render for Described {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Input::new("note", "Note")
                .description("Shown to the courier.")
                .required(true)
                .error(if self.1 { "Add a note." } else { "" })
                .read_only(self.1)
                .build(&self.0, window, cx)
        }
    }
    let (view, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| Editor::multiline("a\nb", window, cx));
        editor.focus_handle(cx).focus(window, cx);
        Described(editor, false)
    });
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let node = |cx: &mut VisualTestContext| {
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let tree: serde_json::Value = serde_json::from_str(&tree).unwrap();
        tree["nodes"][tree["gpui_focus"].as_str().unwrap()].clone()
    };
    let field = node(cx);
    assert!(field.to_string().contains("MultilineTextInput"), "{field}");
    assert_eq!(field["aria"]["value"], "a\nb");
    assert_eq!(
        field["aria"]["description"],
        "Required. Shown to the courier."
    );
    view.update(cx, |view, cx| {
        view.1 = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(
        node(cx)["aria"]["description"],
        "Read only. Required. Invalid: Add a note. Shown to the courier."
    );
}

#[gpui::test]
fn a_single_line_editor_leaves_vertical_keys_and_the_wheel_to_its_host(cx: &mut TestAppContext) {
    struct Search {
        editor: Entity<Editor>,
        events: Vec<Event>,
        keys: Vec<String>,
        wheels: usize,
    }
    impl Render for Search {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, _| {
                    view.keys.push(event.keystroke.key.clone());
                }))
                .on_scroll(cx.listener(|view, _, _, _| view.wheels += 1))
                .child(
                    Input::new("note", "Search")
                        .build(&self.editor, window, cx)
                        .w(px(60.)),
                )
        }
    }
    let (view, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| Editor::new("a\r\nb\tc", window, cx));
        editor.focus_handle(cx).focus(window, cx);
        cx.subscribe(&editor, |view: &mut Search, _, event: &Event, _| {
            view.events.push(*event);
        })
        .detach();
        Search {
            editor,
            events: Vec::new(),
            keys: Vec::new(),
            wheels: 0,
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let editor = view.read_with(cx, |view, _| view.editor.clone());
    cx.simulate_keystrokes("up down pageup pagedown secondary-enter enter home");
    assert_eq!(selection(&editor, cx), 0..0);
    cx.simulate_keystrokes("end");
    assert_eq!(selection(&editor, cx), 5..5);
    wheel(-1., cx);
    assert_eq!(text(&editor, cx), "a b c");
    view.read_with(cx, |view, _| {
        assert_eq!(view.keys, ["up", "down", "pageup", "pagedown", "enter"]);
        assert_eq!(view.events, [Event::Focus(true), Event::Submit]);
        assert_eq!(view.wheels, 1);
    });
}
