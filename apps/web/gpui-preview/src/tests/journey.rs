use super::super::{Gallery, samples};
use super::{configure, enter};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};

fn press(cx: &mut VisualTestContext, key: &'static str) {
    let spot = cx.debug_bounds(key).unwrap().center();
    cx.simulate_click(spot, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn another_page_brings_other_invoices_wide_and_narrow(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("pagination", window, cx));
    let page = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.journey.page);
    for (width, go) in [(640., "pages-page-7"), (264., "pages-next")] {
        cx.simulate_resize(size(px(width), px(288.)));
        configure(&view, cx, "pagination", false);
        let before = page(cx);
        assert_eq!(cx.debug_bounds("pages-status").is_some(), width < 300.);
        press(cx, go);
        assert_eq!(page(cx), before + 1);
    }
    configure(&view, cx, "pagination", true);
    press(cx, "pages-next");
    assert_eq!(page(cx), samples::PAGE + 2);
}

#[gpui::test]
fn the_steps_and_the_buttons_agree_until_the_workspace_is_ready(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("stepper", window, cx));
    for width in [640., 264.] {
        cx.simulate_resize(size(px(width), px(320.)));
        view.update(cx, |s, cx| {
            s.journey.setup = samples::Setup::default();
            cx.notify();
        });
        configure(&view, cx, "stepper", false);
        let setup = |cx: &VisualTestContext| view.read_with(cx, |s, _| s.journey.setup);
        // Past the steps and, unless it is disabled, the Back button.
        let focus_next_button = |cx: &mut VisualTestContext, stops| {
            for _ in 0..stops {
                cx.simulate_keystrokes("tab");
            }
        };
        let next = |cx: &mut VisualTestContext| {
            enter(cx);
            cx.run_until_parked();
        };
        press(cx, "plan");
        focus_next_button(cx, 2);
        next(cx);
        next(cx);
        assert_eq!(setup(cx).key(), "link", "a taken link holds up the end");
        press(cx, "name");
        assert_eq!(setup(cx).key(), "name");
        focus_next_button(cx, 1);
        for _ in 0..4 {
            next(cx);
        }
        assert!(setup(cx).ready);
    }
}

#[gpui::test]
fn a_parcel_is_confirmed_and_undone_without_losing_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("timeline", window, cx));
    configure(&view, cx, "timeline", false);
    cx.update(gpui::Window::focus_next);
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    for delivered in [true, false] {
        enter(cx);
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |s, _| s.journey.delivered), delivered);
    }
}
