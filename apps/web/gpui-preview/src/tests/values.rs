use super::super::{Gallery, samples};
use super::configure;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use leno_gpui_ui::color_picker::Color;

#[gpui::test]
fn the_score_changes_from_the_keyboard_until_it_is_removed(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("rating", window, cx));
    configure(&view, cx, "rating", false);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    let score = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.values.score);
    cx.simulate_keystrokes("right right");
    assert_eq!(score(cx), Some(4.5));
    cx.simulate_keystrokes("delete");
    assert_eq!(score(cx), None);
    configure(&view, cx, "rating", true);
    cx.simulate_keystrokes("right");
    assert_eq!(score(cx), None);
}

#[gpui::test]
fn presets_and_typed_colors_change_the_accent(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Gallery::new("color-picker", window, cx)
    });
    configure(&view, cx, "color-picker", false);
    let accent = |cx: &VisualTestContext| {
        view.read_with(cx, |s, cx| s.values.accent.read(cx).color().to_packed())
    };
    let click = |cx: &mut VisualTestContext, key: &'static str| {
        let spot = cx.debug_bounds(key).unwrap().center();
        cx.simulate_click(spot, Modifiers::default());
        cx.run_until_parked();
    };
    click(cx, "accent-swatch-2");
    assert_eq!(accent(cx), samples::ACCENTS[2].1);
    for (text, packed) in [
        ("#0ea5e9", 0x0e_a5_e9),
        ("rgb(20 184 166)", 0x14_b8_a6),
        ("oklch(0.6231 0.188 259.81)", 0x3b_82_f6),
    ] {
        click(cx, "accent-text");
        cx.simulate_keystrokes("secondary-a");
        cx.simulate_input(text);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(accent(cx), packed, "{text}");
    }
    assert!(Color::packed(0x3b_82_f6).contrast(Color::BLACK) > 4.5);
}

#[gpui::test]
fn an_empty_title_is_refused_and_an_empty_summary_is_not(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Gallery::new("editable", window, cx)
    });
    configure(&view, cx, "editable", false);
    let texts = |cx: &VisualTestContext| {
        view.read_with(cx, |s, _| {
            (s.values.title.to_string(), s.values.summary.to_string())
        })
    };
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter backspace enter");
    assert!(cx.debug_bounds("title-error").is_some());
    assert_eq!(texts(cx).0, samples::PLAN.0);
    cx.simulate_input("Roof plan");
    cx.simulate_keystrokes("enter");
    assert!(cx.debug_bounds("title-error").is_none());
    cx.simulate_keystrokes("tab enter backspace enter");
    assert_eq!(texts(cx), ("Roof plan".to_owned(), String::new()));
}
