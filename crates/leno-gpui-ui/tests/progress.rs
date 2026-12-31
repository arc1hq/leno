use std::time::Duration;

use gpui::{
    Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext, Window, div, prelude::*,
    px, size,
};
use leno_gpui_ui::{Progress, Theme, theme, theme::PROGRESS};

const WIDTH: f32 = 200.;

struct Fixture {
    style: Theme,
    value: Option<f64>,
    label: bool,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = Progress::new(self.style, "Upload", self.value)
            .range(0., 8.)
            .label(self.label)
            .format(|value| format!("{value} of 8 files"))
            .build("upload", window, cx)
            .debug_selector(|| "upload".into());
        div().size_full().child(div().w(px(WIDTH)).child(bar))
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, scale: f32, value: Option<f64>) -> Self {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            style: theme(false).with_motion_scale(scale),
            value,
            label: false,
        });
        cx.simulate_resize(size(px(480.), px(200.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Fixture)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.cx.executor().advance_clock(Duration::from_millis(20));
            self.cx.update(Window::simulate_next_frame);
            self.cx.run_until_parked();
        }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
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
fn the_fill_eases_to_each_value_unless_motion_is_off(cx: &mut TestAppContext) {
    for (scale, reduce) in [(1., false), (0., false), (1., true)] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let still = scale == 0. || reduce;
        let mut app = App::new(cx, scale, Some(2.));
        let track = app.rect("progress-track");
        assert_eq!(track.size, size(px(WIDTH), px(PROGRESS.track)));
        assert_eq!(app.rect("progress-bar").size.width, px(WIDTH / 4.));
        app.set(|this| this.value = Some(6.));
        app.frames(3);
        let width = app.rect("progress-bar").size.width;
        assert!(width > px(WIDTH / 4.), "{width:?}");
        assert_eq!(width == px(WIDTH * 0.75), still, "{width:?}");
        app.frames(60);
        assert_eq!(app.rect("progress-bar").size.width, px(WIDTH * 0.75));
    }
}

#[gpui::test]
fn values_outside_the_range_stop_at_its_ends(cx: &mut TestAppContext) {
    for (value, width) in [(-3., 0.), (0., 0.), (8., WIDTH), (90., WIDTH)] {
        let mut app = App::new(cx, 0., Some(value));
        assert_eq!(app.rect("progress-bar").size.width, px(width));
    }
}

#[gpui::test]
fn an_unknown_amount_sweeps_across_the_track(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 1., None);
    let mut seen = Vec::new();
    for _ in 0..60 {
        app.frames(1);
        let bar = app.rect("progress-bar");
        assert_eq!(bar.size.width, px(WIDTH * PROGRESS.bar));
        seen.push(bar.left());
    }
    assert!(seen.iter().any(|left| *left < px(0.)), "{seen:?}");
    assert!(seen.iter().any(|left| *left > px(WIDTH * 0.9)), "{seen:?}");
}

#[gpui::test]
fn reduced_motion_and_no_motion_hold_an_unknown_bar_in_place(cx: &mut TestAppContext) {
    for (scale, reduce) in [(0., false), (1., true)] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let mut app = App::new(cx, scale, None);
        for _ in 0..10 {
            app.frames(5);
            let bar = app.rect("progress-bar");
            assert_eq!((bar.left(), bar.size.width), (px(0.), px(WIDTH)));
        }
    }
}

#[gpui::test]
fn the_role_carries_a_range_only_while_the_amount_is_known(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 1., Some(3.));
    let heard = app.heard();
    for part in [
        "\"role\":\"ProgressIndicator\"",
        "\"label\":\"Upload\"",
        "\"numeric_value\":3.0",
        "\"min_numeric_value\":0.0",
        "\"max_numeric_value\":8.0",
        "\"value\":\"3of8files\"",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
    app.set(|this| this.value = None);
    let heard = app.heard();
    assert!(heard.contains("\"role\":\"ProgressIndicator\""), "{heard}");
    assert!(!heard.contains("numeric_value"), "{heard}");
    assert!(!heard.contains("\"value\""), "{heard}");
}

#[gpui::test]
fn the_label_row_sits_above_the_track(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 1., Some(3.));
    assert_eq!(app.rect("upload").size.height, px(PROGRESS.track));
    app.set(|this| this.label = true);
    let tall = PROGRESS.track + PROGRESS.gap + PROGRESS.label.line_height;
    assert_eq!(app.rect("upload").size.height, px(tall));
    assert_eq!(app.rect("progress-track").bottom(), px(tall));
}
