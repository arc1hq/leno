use gpui::{
    App, Context, FocusHandle, KeyUpEvent, Keystroke, Modifiers, MouseButton, Render,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno::Reason;
use leno_gpui::panels::{Popup, Surface};

fn activate(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke {
        key: key.to_owned(),
        ..Keystroke::default()
    };
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent { keystroke });
}

struct Fixture {
    popup: Popup,
    first: FocusHandle,
    last: FocusHandle,
    outside: FocusHandle,
    disabled: bool,
    mounted: bool,
    behind: usize,
}

impl Fixture {
    fn new(popup: Popup, window: &mut Window, cx: &mut App) -> Self {
        window.activate_window();
        popup.trigger_focus().focus(window, cx);
        let first = cx.focus_handle().tab_stop(true);
        popup.set_initial_focus(Some(first.clone()));
        Self {
            popup,
            first,
            last: cx.focus_handle().tab_stop(true),
            outside: cx.focus_handle().tab_stop(true),
            disabled: false,
            mounted: true,
            behind: 0,
        }
    }
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = div()
            .id("show")
            .w(px(80.))
            .h(px(32.))
            .debug_selector(|| "trigger".into());
        let surface = |_: &Window| {
            Surface::new(
                div()
                    .id("popup")
                    .flex()
                    .flex_col()
                    .w(px(160.))
                    .h(px(96.))
                    .debug_selector(|| "surface".into())
                    .child(div().id("first").track_focus(&self.first).size(px(25.)))
                    .child(div().id("last").track_focus(&self.last).size(px(25.))),
            )
        };
        let control = self
            .popup
            .render(trigger, self.disabled, surface, window, cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_end()
            .justify_end()
            .child(
                div()
                    .id("outside")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(32.))
                    .track_focus(&self.outside)
                    .on_click(cx.listener(|this, _, _, _| this.behind += 1)),
            )
            .when(self.mounted, |root| root.child(control))
    }
}

#[gpui::test]
fn dialog_traps_both_tab_directions_and_restores_its_trigger(cx: &mut TestAppContext) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::dialog("dialog", cx), window, cx));
    activate(cx, "enter");
    let popup = view.read_with(cx, |state, _| state.popup.clone());
    assert!(popup.is_open());
    assert_eq!(popup.reason(), Reason::TriggerPress);
    cx.update(|window, cx| assert!(view.read(cx).first.is_focused(window)));
    cx.simulate_keystrokes("shift-tab");
    cx.update(|window, cx| assert!(view.read(cx).last.is_focused(window)));
    cx.simulate_keystrokes("tab");
    cx.update(|window, cx| assert!(view.read(cx).first.is_focused(window)));
    cx.simulate_keystrokes("escape");
    let popup = view.read_with(cx, |state, _| state.popup.clone());
    assert!(!popup.is_open());
    assert_eq!(popup.reason(), Reason::EscapeKey);
    cx.update(|window, cx| assert!(view.read(cx).popup.trigger_focus().is_focused(window)));
}

#[gpui::test]
fn backdrop_requires_a_complete_press_and_never_activates_the_underlying_control(
    cx: &mut TestAppContext,
) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::dialog("dialog", cx), window, cx));
    activate(cx, "space");
    let content = cx.debug_bounds("surface").unwrap().center();
    let backdrop = point(px(10.), px(10.));
    cx.simulate_mouse_down(content, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(backdrop, MouseButton::Left, Modifiers::default());
    assert!(view.read_with(cx, |state, _| state.popup.is_open()));
    cx.simulate_click(backdrop, Modifiers::default());
    let popup = view.read_with(cx, |state, _| state.popup.clone());
    assert!(!popup.is_open());
    assert_eq!(popup.reason(), Reason::OutsidePress);
    assert_eq!(view.read_with(cx, |state, _| state.behind), 0);
}

#[gpui::test]
fn alert_ignores_outside_clicks_and_respects_escape_policy(cx: &mut TestAppContext) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::alert_dialog("alert", cx), window, cx));
    let popup = view.read_with(cx, |state, _| state.popup.clone());
    popup.set_dismissible(false);
    activate(cx, "enter");
    cx.simulate_keystrokes("escape");
    assert!(popup.is_open());
    popup.set_dismissible(true);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    assert!(popup.is_open());
    assert_eq!(view.read_with(cx, |state, _| state.behind), 0);
    cx.simulate_keystrokes("escape");
    assert!(!popup.is_open());
}

#[gpui::test]
fn popover_flips_above_a_corner_trigger_and_does_not_consume_an_outside_click(
    cx: &mut TestAppContext,
) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::popover("info", cx), window, cx));
    cx.simulate_resize(size(px(320.), px(240.)));
    cx.run_until_parked();
    let trigger = cx.debug_bounds("trigger").unwrap();
    cx.simulate_click(trigger.center(), Modifiers::default());
    let panel = cx.debug_bounds("surface").unwrap();
    assert!(panel.bottom() <= trigger.top(), "{panel:?} {trigger:?}");
    assert!(panel.right() <= trigger.right());
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    let popup = view.read_with(cx, |state, _| state.popup.clone());
    assert!(!popup.is_open());
    assert_eq!(view.read_with(cx, |state, _| state.behind), 1);
    cx.update(|window, cx| assert!(view.read(cx).outside.is_focused(window)));
}

#[gpui::test]
fn popover_tab_leaves_the_last_action_for_the_next_control_after_its_trigger(
    cx: &mut TestAppContext,
) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::popover("info", cx), window, cx));
    activate(cx, "enter");
    cx.simulate_keystrokes("tab");
    cx.update(|window, cx| assert!(view.read(cx).last.is_focused(window)));
    cx.simulate_keystrokes("tab");
    assert!(!view.read_with(cx, |state, _| state.popup.is_open()));
    cx.update(|window, cx| assert!(view.read(cx).outside.is_focused(window)));
}

#[gpui::test]
fn disabled_trigger_never_opens_but_an_imperative_dialog_restores_its_opener(
    cx: &mut TestAppContext,
) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::dialog("edit", cx), window, cx));
    let popup = view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
        v.popup.clone()
    });
    cx.run_until_parked();
    let trigger = cx.debug_bounds("trigger").unwrap();
    cx.simulate_click(trigger.center(), Modifiers::default());
    assert!(!popup.is_open());
    cx.update(|window, cx| {
        let outside = view.read(cx).outside.clone();
        outside.focus(window, cx);
        popup.open(window, cx);
    });
    cx.run_until_parked();
    assert!(popup.is_open());
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| assert!(view.read(cx).outside.is_focused(window)));
}

#[gpui::test]
fn removing_an_open_modal_releases_its_focus_scope(cx: &mut TestAppContext) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::dialog("edit", cx), window, cx));
    activate(cx, "enter");
    let popup = view.update(cx, |v, cx| {
        v.mounted = false;
        cx.notify();
        v.popup.clone()
    });
    cx.run_until_parked();
    assert!(!popup.is_open());
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.update(|window, cx| assert!(view.read(cx).outside.is_focused(window)));
}

#[gpui::test]
fn pressing_the_same_trigger_again_closes_the_popover(cx: &mut TestAppContext) {
    let (view, cx) =
        cx.add_window_view(|window, cx| Fixture::new(Popup::popover("info", cx), window, cx));
    let point = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_click(point, Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.popup.is_open()));
    cx.simulate_click(point, Modifiers::default());
    cx.update(|window, cx| {
        let popup = &view.read(cx).popup;
        assert!(!popup.is_open());
        assert!(popup.trigger_focus().is_focused(window));
    });
}
