use gpui::{
    Context, KeyUpEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext, Window, div,
    point, prelude::*, px, size,
};
use leno_gpui_ui::{Panel, Popup, theme};

struct Editor {
    form: Popup,
    alert: Popup,
    confirmed: usize,
    animate: bool,
}

impl Editor {
    fn popover(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut editor = Self::new(window, cx);
        editor.form = Popup::popover("popover", cx);
        editor.form.trigger_focus().focus(window, cx);
        editor
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let form = Popup::dialog("edit", cx);
        window.activate_window();
        form.trigger_focus().focus(window, cx);
        Self {
            form,
            alert: Popup::alert_dialog("alert", cx),
            confirmed: 0,
            animate: false,
        }
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(false).with_motion_scale(f32::from(self.animate));
        let alert = Panel::new(
            colors,
            "Discard draft",
            "Discard changes?",
            "This action cannot be undone.",
            "Cancel",
        )
        .confirm(
            "Discard",
            cx.listener(|editor, _, _, _| {
                assert!(!editor.alert.is_open());
                editor.confirmed += 1;
            }),
        )
        .content(div().h(px(10.)).debug_selector(|| "warning".into()))
        .build(&self.alert, window, cx)
        .debug_selector(|| "discard".into());
        let modal = Panel::new(colors, "Edit", "File details", "Format and size", "Close")
            .content(alert)
            .build(&self.form, window, cx)
            .debug_selector(|| "edit".into());
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(modal)
    }
}

fn activate(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: "enter".into(),
            ..Keystroke::default()
        },
    });
}

#[gpui::test]
fn escape_unwinds_nested_layers_and_returns_to_each_trigger(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::new);
    activate(cx);
    cx.update(|window, cx| assert!(view.read(cx).form.close_focus().is_focused(window)));
    cx.simulate_keystrokes("shift-tab");
    cx.update(|window, cx| assert!(view.read(cx).alert.trigger_focus().is_focused(window)));
    activate(cx);
    cx.update(|window, cx| assert!(view.read(cx).alert.close_focus().is_focused(window)));
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        let editor = view.read(cx);
        assert!(editor.form.is_open());
        assert!(!editor.alert.is_open());
        assert!(editor.alert.trigger_focus().is_focused(window));
    });
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        let editor = view.read(cx);
        assert!(!editor.form.is_open());
        assert!(editor.form.trigger_focus().is_focused(window));
        assert_eq!(editor.confirmed, 0);
    });
}

#[gpui::test]
fn confirmation_at_narrow_width_requires_an_explicit_choice(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::new);
    cx.simulate_resize(size(px(296.), px(302.)));
    cx.run_until_parked();
    activate(cx);
    let trigger = cx.debug_bounds("discard").unwrap();
    assert!(
        trigger.size.width > px(80.) && trigger.size.height > px(20.),
        "{trigger:?}"
    );
    cx.simulate_click(trigger.center(), Modifiers::default());
    let content = cx.debug_bounds("warning").unwrap();
    assert!(
        content.left() >= px(0.) && content.right() <= px(296.),
        "{content:?}"
    );
    cx.simulate_click(point(px(3.), px(3.)), Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.alert.is_open()));
    activate(cx);
    assert_eq!(view.read_with(cx, |v, _| v.confirmed), 0);
    cx.simulate_click(trigger.center(), Modifiers::default());
    cx.simulate_keystrokes("tab");
    activate(cx);
    cx.update(|window, cx| {
        let editor = view.read(cx);
        assert!(editor.form.is_open());
        assert!(!editor.alert.is_open());
        assert!(editor.alert.trigger_focus().is_focused(window));
        assert_eq!(editor.confirmed, 1);
    });
}

#[gpui::test]
fn closing_the_outer_dialog_does_not_leave_an_orphan_modal(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::new);
    activate(cx);
    cx.simulate_keystrokes("shift-tab");
    activate(cx);
    assert!(view.read_with(cx, |v, _| v.alert.is_open()));
    cx.update(|window, cx| {
        let outer = view.read(cx).form.clone();
        outer.close(window, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let editor = view.read(cx);
        assert!(!editor.form.is_open());
        assert!(!editor.alert.is_open());
        assert!(editor.form.trigger_focus().is_focused(window));
    });
}

#[gpui::test]
fn mounted_exit_releases_interaction_before_the_last_frame(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::new);
    view.update(cx, |v, cx| {
        v.animate = true;
        cx.notify();
    });
    cx.run_until_parked();
    activate(cx);
    advance(cx, 100);
    assert!(cx.debug_bounds("discard").is_some());
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("discard").is_some());
    cx.update(|window, cx| assert!(view.read(cx).form.trigger_focus().is_focused(window)));
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.update(|window, cx| assert!(view.read(cx).form.trigger_focus().is_focused(window)));
    advance(cx, 90);
    assert!(cx.debug_bounds("discard").is_none());
    cx.update(|_, cx| cx.set_reduce_motion(true));
    activate(cx);
    assert!(cx.debug_bounds("discard").is_some());
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("discard").is_none());
}

#[gpui::test]
fn popover_tab_reaches_the_content_and_close_action(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::popover);
    cx.simulate_resize(size(px(268.), px(314.)));
    cx.run_until_parked();
    activate(cx);
    let content = cx.debug_bounds("discard").unwrap();
    assert!(
        content.left() >= px(8.) && content.right() <= px(260.),
        "{content:?}"
    );
    cx.simulate_keystrokes("tab");
    cx.update(|window, cx| assert!(view.read(cx).alert.trigger_focus().is_focused(window)));
    cx.simulate_keystrokes("tab");
    cx.update(|window, cx| assert!(view.read(cx).form.close_focus().is_focused(window)));
    activate(cx);
    cx.update(|window, cx| {
        let editor = view.read(cx);
        assert!(!editor.form.is_open());
        assert!(editor.form.trigger_focus().is_focused(window));
    });
}

#[gpui::test]
fn short_viewport_keeps_the_popover_clear_of_its_trigger(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::popover);
    cx.simulate_resize(size(px(236.), px(208.)));
    cx.run_until_parked();
    let trigger = cx.debug_bounds("edit").unwrap().center();
    cx.simulate_click(trigger, Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.form.is_open()));
    cx.simulate_click(trigger, Modifiers::default());
    assert!(!view.read_with(cx, |v, _| v.form.is_open()));
}

fn advance(cx: &mut VisualTestContext, millis: u64) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(millis));
    cx.update(Window::simulate_next_frame);
    cx.run_until_parked();
}

fn surface_opacity(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .filter(|q| q.bounds.size.width.0 > 140.)
            .filter_map(|q| q.background.as_solid())
            .find(|color| color.l > 0.99)
            .map_or(0., |color| color.a)
    })
}

#[gpui::test]
fn interrupted_dialog_fades_reverse_from_the_last_painted_opacity(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::new);
    view.update(cx, |v, cx| {
        v.animate = true;
        cx.notify();
    });
    cx.run_until_parked();
    activate(cx);
    advance(cx, 32);
    let opening = surface_opacity(cx);
    assert!(opening > 0. && opening < 1., "{opening}");
    cx.simulate_keystrokes("escape");
    let closing = surface_opacity(cx);
    assert!((closing - opening).abs() < 0.01, "{opening} -> {closing}");
    advance(cx, 24);
    let fading = surface_opacity(cx);
    assert!(fading > 0. && fading < closing, "{closing} -> {fading}");
    activate(cx);
    let reopening = surface_opacity(cx);
    assert!((reopening - fading).abs() < 0.01, "{fading} -> {reopening}");
    advance(cx, 100);
    assert!(surface_opacity(cx) > 0.99);
    cx.update(|window, cx| assert!(view.read(cx).form.close_focus().is_focused(window)));
}

struct Nested {
    popup: Popup,
    format: leno_gpui_ui::select::Model,
    chosen: gpui::SharedString,
}

impl Render for Nested {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let items = ["a", "b", "c"].map(|key| leno_gpui_ui::select::Item::new(key, key));
        let pick = cx.listener(|view, key: &gpui::SharedString, _, cx| {
            view.chosen = key.clone();
            cx.notify();
        });
        let format = leno_gpui_ui::Select::new(t, "Format").build(
            &self.format,
            &items,
            Some(&self.chosen),
            pick,
            window,
            cx,
        );
        Panel::new(t, "Open", "Filters", "", "Close")
            .content(format)
            .build(&self.popup, window, cx)
    }
}

#[gpui::test]
fn a_select_list_is_not_outside_its_popover(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Nested {
            popup: Popup::popover("filters", cx),
            format: leno_gpui_ui::select::Model::new("format", cx),
            chosen: "a".into(),
        }
    });
    let popup = view.read_with(cx, |view, _| view.popup.clone());
    cx.update(|window, cx| popup.open(window, cx));
    cx.run_until_parked();
    let trigger = cx.debug_bounds("format").unwrap();
    cx.simulate_click(trigger.center(), Modifiers::default());
    cx.run_until_parked();
    let row = cx.debug_bounds("format:option:2").unwrap();
    cx.simulate_click(row.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.chosen.clone()), "c");
    assert!(popup.is_open());
}

#[gpui::test]
fn a_popover_that_loses_focus_is_gone_at_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(Editor::popover);
    activate(cx);
    assert!(cx.debug_bounds("discard").is_some());
    cx.update(Window::blur);
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.form.is_open()));
    assert!(cx.debug_bounds("discard").is_none());
}
