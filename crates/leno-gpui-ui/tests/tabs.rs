#![cfg(test)]

use gpui::{
    Background, Bounds, Context, KeyUpEvent, Keystroke, Modifiers, Pixels, SharedString,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use leno_gpui_ui::{
    Density, Orientation,
    tabs::{Activation, TabVariant, Tabs},
    theme,
};
use std::time::Duration;

struct Fixture {
    value: SharedString,
    variant: TabVariant,
    activation: Activation,
    orientation: Orientation,
    density: Density,
    disabled: bool,
    scale: f32,
    changes: usize,
    rtl: bool,
    hide_last: bool,
}

impl Fixture {
    fn new(variant: TabVariant) -> Self {
        Self {
            value: "first".into(),
            variant,
            activation: Activation::Automatic,
            orientation: Orientation::Horizontal,
            density: Density::Regular,
            disabled: false,
            scale: 1.,
            changes: 0,
            rtl: false,
            hide_last: false,
        }
    }
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = Tabs::new("view", "View")
            .orientation(self.orientation)
            .activation(self.activation)
            .density(self.density)
            .disabled(self.disabled)
            .rtl(self.rtl)
            .variant(self.variant)
            .tab("first", "First")
            .tab_enabled("second", "Second", false);
        let tabs = if self.hide_last {
            tabs
        } else {
            tabs.tab("third", "Third choice")
        };
        let width = match (self.orientation, self.density) {
            (Orientation::Horizontal, _) => 300.,
            (Orientation::Vertical, Density::Regular) => 248.,
            (Orientation::Vertical, Density::Compact) => 232.,
        };
        div().w(px(width)).child(tabs.build(
            theme(false).with_motion_scale(self.scale),
            &self.value,
            |key| div().h(px(28.)).debug_selector(|| key.to_owned()),
            cx.listener(|view, key, _, cx| {
                view.value.clone_from(key);
                view.changes += 1;
                cx.notify();
            }),
        ))
    }
}

fn advance(cx: &mut VisualTestContext, millis: u64) {
    cx.background_executor
        .advance_clock(Duration::from_millis(millis));
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
    });
    cx.run_until_parked();
}

fn indicator(cx: &mut VisualTestContext, variant: TabVariant) -> (f32, f32) {
    let bounds = indicator_bounds(cx, variant);
    (bounds.origin.x.into(), bounds.size.width.into())
}

fn indicator_bounds(cx: &mut VisualTestContext, variant: TabVariant) -> Bounds<Pixels> {
    let theme = theme(false);
    let color = Background::from(match variant {
        TabVariant::Line => theme.accent,
        TabVariant::Pill => theme.key_surface,
    });
    cx.update(|window, _| {
        let bounds = window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.background == color)
            .unwrap()
            .bounds;
        bounds.map(|v| px(v.0 / window.scale_factor()))
    })
}

#[gpui::test]
fn both_indicators_follow_the_panel_and_reverse_while_moving(cx: &mut TestAppContext) {
    for variant in [TabVariant::Line, TabVariant::Pill] {
        let (_, cx) = cx.add_window_view(|_, _| Fixture::new(variant));
        cx.update(Window::focus_next);
        cx.run_until_parked();
        let start = indicator(cx, variant);
        assert!(cx.debug_bounds("first").is_some());
        cx.simulate_keystrokes("end");
        assert!(cx.debug_bounds("third").is_some());
        assert_eq!(start, indicator(cx, variant));
        advance(cx, 52);
        let moving = indicator(cx, variant);
        assert!(moving.0 > start.0, "{variant:?}: {start:?} -> {moving:?}");
        cx.simulate_keystrokes("home");
        assert_eq!(indicator(cx, variant), moving);
        advance(cx, 230);
        assert_eq!(indicator(cx, variant), start);
        cx.simulate_keystrokes("end");
        advance(cx, 230);
        let end = indicator(cx, variant);
        assert!(end.0 > moving.0);
        advance(cx, 500);
        assert_eq!(end, indicator(cx, variant));
    }
}

#[gpui::test]
fn pointer_activation_ignores_disabled_and_already_selected_slots(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        scale: 0.,
        ..Fixture::new(TabVariant::Pill)
    });
    let click = |cx: &mut VisualTestContext, x| {
        cx.simulate_click(point(px(x), px(16.)), Modifiers::default());
    };
    click(cx, 150.);
    click(cx, 45.);
    assert_eq!(view.read_with(cx, |s, _| s.changes), 0);
    click(cx, 245.);
    assert_eq!(view.read_with(cx, |s, _| s.changes), 1);
    let (left, width) = indicator(cx, TabVariant::Pill);
    assert!(left > width * 1.9);
    assert!(cx.debug_bounds("third").is_some());
    cx.simulate_keystrokes("right");
    assert_eq!(view.read_with(cx, |s, _| s.changes), 2);
    assert!(cx.debug_bounds("first").is_some());
}

#[gpui::test]
fn manual_rtl_tabs_keep_focus_separate_until_activation(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        activation: Activation::Manual,
        rtl: true,
        ..Fixture::new(TabVariant::Line)
    });
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("left left");
    assert_eq!(view.read_with(cx, |s, _| s.changes), 0);
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap());
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent { keystroke });
    assert_eq!(view.read_with(cx, |s, _| s.changes), 1);
    assert!(cx.debug_bounds("third").is_some());
    view.update(cx, |s, cx| {
        s.hide_last = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("first").is_some());
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
}

fn activate(cx: &mut VisualTestContext, key: &str) {
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent { keystroke });
}

#[gpui::test]
fn unavailable_tabs_can_be_focused_without_selecting_them(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture::new(TabVariant::Pill));
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let first = cx.update(|window, cx| window.focused(cx).unwrap());
    cx.simulate_keystrokes("right");
    assert!(cx.update(|window, _| !first.is_focused(window)));
    activate(cx, "enter");
    activate(cx, "space");
    assert_eq!(view.read_with(cx, |s, _| s.changes), 0);
    assert!(cx.debug_bounds("first").is_some());
    cx.simulate_keystrokes("right");
    assert_eq!(view.read_with(cx, |s, _| s.changes), 1);
    assert!(cx.debug_bounds("third").is_some());
}

#[gpui::test]
fn returning_to_manual_tabs_enters_at_the_selected_item(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Fixture {
        activation: Activation::Manual,
        ..Fixture::new(TabVariant::Line)
    });
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let first = cx.update(|window, cx| window.focused(cx).unwrap());
    cx.simulate_keystrokes("end");
    assert!(cx.update(|window, _| !first.is_focused(window)));
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.update(Window::focus_prev);
    cx.run_until_parked();
    assert!(cx.update(|window, _| first.is_focused(window)));
}

#[gpui::test]
fn vertical_indicators_follow_up_down_and_preserve_the_panel_gap(cx: &mut TestAppContext) {
    for variant in [TabVariant::Line, TabVariant::Pill] {
        let (_, cx) = cx.add_window_view(|_, _| Fixture {
            orientation: Orientation::Vertical,
            ..Fixture::new(variant)
        });
        cx.update(Window::focus_next);
        cx.run_until_parked();
        let first = indicator_bounds(cx, variant);
        let panel = cx.debug_bounds("first").unwrap();
        assert_eq!(panel.left(), px(112.));
        assert_eq!(panel.right(), px(248.));
        assert_eq!(first.size.height, px(32.));
        match variant {
            TabVariant::Line => {
                assert_eq!(first.size.width, px(2.));
                assert_eq!(first.right(), px(95.));
            }
            TabVariant::Pill => {
                assert_eq!(first.left(), px(2.));
                assert_eq!(first.right(), px(94.));
            }
        }
        cx.simulate_keystrokes("left right down");
        assert!(cx.debug_bounds("first").is_some());
        cx.simulate_keystrokes("down");
        assert!(cx.debug_bounds("third").is_some());
        assert_eq!(indicator_bounds(cx, variant), first);
        advance(cx, 50);
        let moving = indicator_bounds(cx, variant);
        assert_eq!(moving.left(), first.left());
        assert!(moving.top() > first.top());
        cx.simulate_keystrokes("up up");
        assert_eq!(indicator_bounds(cx, variant), moving);
        advance(cx, 230);
        assert_eq!(indicator_bounds(cx, variant), first);
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.simulate_keystrokes("up");
        let last = indicator_bounds(cx, variant);
        assert!(last.top() > moving.top());
        assert_eq!(last.left(), first.left());
        cx.update(|_, cx| cx.set_reduce_motion(false));
    }
}

#[gpui::test]
fn vertical_rtl_places_the_rule_next_to_the_panel_and_honors_manual_activation(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        orientation: Orientation::Vertical,
        density: Density::Compact,
        activation: Activation::Manual,
        rtl: true,
        scale: 0.,
        ..Fixture::new(TabVariant::Line)
    });
    let panel = cx.debug_bounds("first").unwrap();
    assert_eq!(panel.left(), px(0.));
    assert_eq!(panel.right(), px(128.));
    let first = indicator_bounds(cx, TabVariant::Line);
    assert_eq!(first.left(), px(145.));
    assert_eq!(first.size.height, px(28.));
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("down down");
    assert_eq!(first, indicator_bounds(cx, TabVariant::Line));
    activate(cx, "enter");
    assert!(cx.debug_bounds("third").is_some());
    let last = indicator_bounds(cx, TabVariant::Line);
    assert_eq!(last.top(), first.top() + px(64.));
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_click(point(px(180.), first.center().y), Modifiers::default());
    cx.simulate_keystrokes("home");
    activate(cx, "space");
    assert_eq!(view.read_with(cx, |s, _| s.changes), 1);
}
