#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext, Window, div, prelude::*,
    px, size,
};
use leno_gpui_ui::{Meter, Theme, theme};

const WIDTH: f32 = 200.;

struct Page {
    style: Theme,
    value: f64,
    label: bool,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let meter = Meter::new(self.style, "Storage", self.value)
            .range(0., 512.)
            .label(self.label)
            .format(|value| format!("{value} GB"))
            .style_bar(|bar| bar.bg(self.style.warning))
            .build("storage", window, cx)
            .debug_selector(|| "storage".into());
        div().size_full().child(div().w(px(WIDTH)).child(meter))
    }
}

fn open(
    cx: &mut TestAppContext,
    scale: f32,
    value: f64,
) -> (gpui::Entity<Page>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, _| Page {
        style: theme(false).with_motion_scale(scale),
        value,
        label: false,
    });
    cx.simulate_resize(size(px(480.), px(200.)));
    cx.run_until_parked();
    (view, cx)
}

fn rect(cx: &mut VisualTestContext, key: &'static str) -> Bounds<Pixels> {
    let bounds = cx.debug_bounds(key);
    assert!(bounds.is_some(), "{key} is missing");
    bounds.unwrap_or_default()
}

#[gpui::test]
fn the_bar_keeps_to_the_range_and_eases_to_a_new_value(cx: &mut TestAppContext) {
    for (value, width) in [(-9., 0.), (128., WIDTH / 4.), (900., WIDTH), (f64::NAN, 0.)] {
        let (_, cx) = open(cx, 0., value);
        assert_eq!(rect(cx, "meter-bar").size.width, px(width), "{value}");
    }
    let (view, cx) = open(cx, 1., 128.);
    view.update(cx, |this, cx| {
        this.value = 384.;
        cx.notify();
    });
    cx.run_until_parked();
    let mut widths = Vec::new();
    for _ in 0..60 {
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
        widths.push(rect(cx, "meter-bar").size.width);
    }
    assert!(
        widths[3] > px(WIDTH / 4.) && widths[3] < px(WIDTH * 0.75),
        "{widths:?}"
    );
    assert_eq!(widths.last(), Some(&px(WIDTH * 0.75)));
}

#[gpui::test]
fn it_is_a_meter_with_its_range_and_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 0., 128.);
    cx.simulate_accessibility_activation();
    let tree: String = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    for part in [
        r#""role":"Meter""#,
        r#""label":"Storage""#,
        r#""numeric_value":128.0"#,
        r#""min_numeric_value":0.0"#,
        r#""max_numeric_value":512.0"#,
        r#""value":"128GB""#,
    ] {
        assert!(tree.contains(part), "{part} {tree}");
    }
    let m = theme(false).metrics.meter;
    assert_eq!(rect(cx, "storage").size.height, px(m.track));
    view.update(cx, |this, cx| {
        this.label = true;
        cx.notify();
    });
    cx.run_until_parked();
    let row = m.label.line_height.max(m.value.line_height);
    assert_eq!(rect(cx, "storage").size.height, px(m.track + m.gap + row));
}
