use std::time::Duration;

use gpui::{
    Anchor, Bounds, Context, Modifiers, Pixels, Render, TestAppContext, VisualTestContext, Window,
    div, prelude::*, px, size,
};
use leno_gpui_ui::{
    ButtonKind, Controls, Panel, Popup, Theme, Tooltip, theme, theme::TOOLTIP, tooltip::Model,
};

const LONG: &str = "Collapse every open section in the outline, including the ones \
    that are scrolled out of view, and remember them for the next visit.";

struct Fixture {
    tip: Option<Model>,
    dialog: Popup,
    style: Theme,
    side: Anchor,
    top: f32,
    text: &'static str,
    disabled: bool,
    presses: usize,
}

impl Fixture {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.activate_window();
        let dialog = Popup::dialog("edit", cx);
        dialog.trigger_focus().focus(window, cx);
        Self {
            tip: Some(Model::new("tip", cx)),
            dialog,
            style: theme(false).with_motion_scale(0.),
            side: Anchor::TopCenter,
            top: 120.,
            text: "Thicken",
            disabled: false,
            presses: 0,
        }
    }

    fn hinted(
        &self,
        key: &'static str,
        hint: Tooltip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let button = Controls::new(self.style)
            .disabled(self.disabled)
            .button(
                key,
                key,
                ButtonKind::Outline,
                cx.listener(|this, _, _, _| this.presses += 1),
            )
            .debug_selector(|| key.into());
        match &self.tip {
            Some(tip) => hint.build(button, tip, window, cx).into_any_element(),
            None => button.into_any_element(),
        }
    }
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bold = Tooltip::new(self.style, "bold", self.text).side(self.side);
        let italic = Tooltip::new(self.style, "italic", "Slant").shortcut("⌘I");
        let save = Tooltip::new(self.style, "save", "Write to disk");
        let save = self.hinted("save", save, window, cx);
        let dialog = Panel::new(self.style, "Edit", "Details", "Change the name.", "Close")
            .content(save)
            .build(&self.dialog.clone(), window, cx);
        div()
            .size_full()
            .p(px(8.))
            .pt(px(self.top))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(self.hinted("bold", bold, window, cx))
                    .child(self.hinted("italic", italic, window, cx)),
            )
            .child(dialog)
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, width: f32, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            let mut fixture = Fixture::new(window, cx);
            change(&mut fixture);
            fixture
        });
        cx.simulate_resize(size(px(width), px(400.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn active(&self) -> Option<String> {
        self.view.read_with(self.cx, |this, _| {
            let tip = this.tip.as_ref()?;
            tip.active().map(|key| key.to_string())
        })
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn hover(&mut self, key: &'static str) {
        let at = self.rect(key).center();
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
    }

    fn rest(&mut self, key: &'static str) {
        self.hover(key);
        self.cx.executor().advance_clock(Duration::from_millis(610));
        self.cx.run_until_parked();
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }
}

#[gpui::test]
fn the_bubble_sits_centered_above_the_control_and_keeps_to_the_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 480., |_| {});
    app.rest("italic");
    let (tip, control) = (app.rect("tip"), app.rect("italic"));
    assert_eq!(tip.bottom() + px(TOOLTIP.gap), control.top());
    assert!((tip.center().x - control.center().x).abs() <= px(1.));

    // No room above: it flips below.
    let mut app = App::new(cx, 480., |this| this.top = 8.);
    app.rest("italic");
    let (tip, control) = (app.rect("tip"), app.rect("italic"));
    assert_eq!(control.bottom() + px(TOOLTIP.gap), tip.top());

    let mut app = App::new(cx, 480., |this| this.side = Anchor::RightCenter);
    app.rest("bold");
    let (tip, control) = (app.rect("tip"), app.rect("bold"));
    assert_eq!(control.right() + px(TOOLTIP.gap), tip.left());
    assert!((tip.center().y - control.center().y).abs() <= px(1.));
}

#[gpui::test]
fn long_text_wraps_at_the_maximum_width_and_in_a_narrow_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 480., |_| {});
    app.rest("bold");
    let single = app.rect("tip").size.height;
    assert_eq!(
        single,
        px(TOOLTIP.font.line_height + TOOLTIP.padding_y * 2.)
    );
    for width in [480., 200.] {
        let mut app = App::new(cx, width, |this| {
            this.text = LONG;
            this.top = 240.;
        });
        app.rest("bold");
        let tip = app.rect("tip");
        assert!(tip.size.width <= px(TOOLTIP.max_width), "{tip:?}");
        assert!(tip.left() >= px(0.) && tip.right() <= px(width), "{tip:?}");
        assert!(tip.size.height > single * 2., "{tip:?} {single:?}");
        assert!(tip.bottom() <= app.rect("bold").top(), "{tip:?}");
    }
}

#[gpui::test]
fn the_text_describes_the_control_and_the_bubble_is_a_tooltip(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 480., |_| {});
    let heard = app.heard();
    assert!(heard.contains("\"description\":\"Thicken\""), "{heard}");
    assert!(heard.contains("\"description\":\"Slant⌘I\""), "{heard}");
    assert!(!heard.contains("\"role\":\"Tooltip\""), "{heard}");
    app.rest("italic");
    let heard = app.heard();
    assert!(heard.contains("\"role\":\"Tooltip\""), "{heard}");
    assert!(heard.contains("\"label\":\"Slant⌘I\""), "{heard}");
}

#[gpui::test]
fn a_dialogs_hint_takes_escape_first_and_leaves_focus_alone(cx: &mut TestAppContext) {
    let app = App::new(cx, 480., |_| {});
    let dialog = app.view.read_with(app.cx, |this, _| this.dialog.clone());
    app.cx.update(|window, cx| dialog.open(window, cx));
    app.cx.run_until_parked();
    app.cx.simulate_keystrokes("shift-tab");
    assert_eq!(app.active().as_deref(), Some("save"));
    app.cx.simulate_keystrokes("escape");
    assert_eq!(app.active(), None);
    assert!(dialog.is_open());
    app.cx.simulate_keystrokes("tab");
    app.cx.update(|window, _| {
        assert!(dialog.close_focus().is_focused(window));
    });
    app.cx.simulate_keystrokes("escape");
    assert!(!dialog.is_open());
}

#[gpui::test]
fn motion_scale_and_reduced_motion_drop_the_fade(cx: &mut TestAppContext) {
    for (scale, reduce, fades) in [(1., false, true), (0., false, false), (1., true, false)] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let mut app = App::new(cx, 480., |this| {
            this.style = theme(false).with_motion_scale(scale);
        });
        app.rest("bold");
        app.cx.executor().advance_clock(Duration::from_secs(1));
        app.cx.update(Window::simulate_next_frame);
        app.cx.run_until_parked();
        assert!(app.cx.debug_bounds("tip").is_some());
        let away = gpui::point(px(470.), px(390.));
        app.cx.simulate_mouse_move(away, None, Modifiers::default());
        app.cx.executor().advance_clock(Duration::from_millis(50));
        app.cx.run_until_parked();
        assert_eq!(app.active(), None);
        assert_eq!(
            app.cx.debug_bounds("tip").is_some(),
            fades,
            "{scale} {reduce}"
        );
    }
}

#[gpui::test]
fn wrapped_buttons_keep_their_place_and_still_press(cx: &mut TestAppContext) {
    let mut plain = App::new(cx, 480., |this| this.tip = None);
    let bounds = ["bold", "italic"].map(|key| plain.rect(key));
    let mut app = App::new(cx, 480., |_| {});
    for (key, bounds) in ["bold", "italic"].into_iter().zip(bounds) {
        assert_eq!(app.rect(key), bounds);
        app.rest(key);
        assert_eq!(app.active().as_deref(), Some(key));
        assert_eq!(app.rect(key), bounds);
        app.cx.simulate_click(bounds.center(), Modifiers::default());
        assert_eq!(app.active(), None);
    }
    assert_eq!(app.view.read_with(app.cx, |this, _| this.presses), 2);
}

#[gpui::test]
fn a_disabled_button_explains_itself_on_hover(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 480., |this| this.disabled = true);
    app.rest("bold");
    assert_eq!(app.active().as_deref(), Some("bold"));
    app.hover("italic");
    assert_eq!(app.active().as_deref(), Some("italic"));
}
