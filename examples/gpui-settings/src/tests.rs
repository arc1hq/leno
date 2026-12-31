use super::*;
use gpui::{KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};

fn activate(cx: &mut VisualTestContext) {
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap());
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent { keystroke });
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let position = cx.debug_bounds(selector).unwrap().center();
    cx.simulate_click(position, Modifiers::default());
}

#[gpui::test]
fn saving_requires_a_name_and_discard_restores_both_fields(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Settings::new);
    click(cx, "autosave");
    click(cx, "save");
    view.read_with(cx, |state, _| {
        assert!(state.autosave);
        assert!(!state.saved.autosave);
    });
    click(cx, "name");
    cx.simulate_keystrokes("a t l a s enter");
    view.read_with(cx, |state, cx| {
        assert_eq!(state.saved.name, "atlas");
        assert!(state.saved.autosave);
        assert!(!state.dirty(cx));
    });
    cx.simulate_keystrokes("x");
    click(cx, "autosave");
    click(cx, "discard");
    cx.update(|window, cx| {
        let state = view.read(cx);
        assert!(state.discard.is_open());
        assert!(state.discard.close_focus().is_focused(window));
    });
    cx.simulate_keystrokes("tab");
    activate(cx);
    cx.update(|window, cx| {
        let state = view.read(cx);
        assert_eq!(state.name.read(cx).text(), "atlas");
        assert!(state.autosave);
        assert!(!state.discard.is_open());
        assert!(!state.dirty(cx));
        assert!(state.name.focus_handle(cx).is_focused(window));
    });
}

#[gpui::test]
fn cancelled_window_close_keeps_the_draft_and_resets_discard_mode(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Settings::new);
    assert!(cx.simulate_close());
    cx.simulate_keystrokes("a");
    assert!(!cx.simulate_close());
    cx.run_until_parked();
    assert!(!cx.simulate_close());
    cx.simulate_click(gpui::point(px(3.), px(3.)), Modifiers::default());
    assert!(view.read_with(cx, |state, _| state.discard.is_open()));
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        let state = view.read(cx);
        assert!(state.name.focus_handle(cx).is_focused(window));
        assert_eq!(state.name.read(cx).text(), "a");
        assert!(!state.discard.is_open());
        assert!(!state.closing);
    });
    cx.simulate_keystrokes("enter");
    assert!(cx.simulate_close());
}

#[gpui::test]
fn confirming_a_close_request_removes_the_window(cx: &mut TestAppContext) {
    let (_, window) = cx.add_window_view(Settings::new);
    window.simulate_keystrokes("a");
    assert!(!window.simulate_close());
    window.run_until_parked();
    window.simulate_keystrokes("tab");
    activate(window);
    assert!(cx.read(|app| app.windows().is_empty()));
}
