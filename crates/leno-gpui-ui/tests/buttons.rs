use gpui::{Context, Modifiers, TestAppContext, Window, div, prelude::*, px};
use leno_gpui_ui::{ButtonKind, ButtonSize, Controls, Status, theme};

#[derive(Default)]
struct Actions {
    size: ButtonSize,
    status: Status,
    presses: usize,
}

impl Render for Actions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = Controls::new(theme(false))
            .button_size(self.size)
            .status(self.status);
        let icon = |name: &'static str| div().size(px(12.)).debug_selector(|| name.into());
        let click = || cx.listener(|s, _, _, _| s.presses += 1);
        let leading = controls
            .button_with_icon(
                "leading",
                "Save",
                ButtonKind::Secondary,
                icon("before"),
                click(),
            )
            .debug_selector(|| "leading".into());
        let trailing = controls
            .button_with_trailing_icon(
                "trailing",
                "Save",
                ButtonKind::Ghost,
                icon("after"),
                click(),
            )
            .debug_selector(|| "trailing".into());
        let link = controls
            .button("link", "Save", ButtonKind::Link, click())
            .debug_selector(|| "link".into());
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.))
            .child(leading)
            .child(trailing)
            .child(link)
    }
}

#[gpui::test]
fn busy_keeps_button_bounds_and_blocks_activation_at_each_size(cx: &mut TestAppContext) {
    let (form, cx) = cx.add_window_view(|_, _| Actions::default());
    for size in [
        ButtonSize::Xs,
        ButtonSize::Sm,
        ButtonSize::Default,
        ButtonSize::Lg,
    ] {
        form.update(cx, |form, cx| {
            form.size = size;
            form.status = Status::Enabled;
            cx.notify();
        });
        cx.run_until_parked();
        let leading = cx.debug_bounds("leading").unwrap();
        let trailing = cx.debug_bounds("trailing").unwrap();
        let link = cx.debug_bounds("link").unwrap();
        assert_eq!(leading.size.height, px(size.metrics(&theme(false)).height));
        assert_eq!(leading.size, trailing.size);
        assert!(cx.debug_bounds("before").unwrap().center().x < leading.center().x);
        assert!(cx.debug_bounds("after").unwrap().center().x > trailing.center().x);
        cx.simulate_click(trailing.center(), Modifiers::default());
        form.update(cx, |form, cx| {
            form.status = Status::Busy;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("leading"), Some(leading));
        assert_eq!(cx.debug_bounds("trailing"), Some(trailing));
        assert_eq!(cx.debug_bounds("link"), Some(link));
        cx.simulate_click(trailing.center(), Modifiers::default());
        cx.simulate_keystrokes("enter");
    }
    assert_eq!(form.read_with(cx, |s, _| s.presses), 4);
}

#[gpui::test]
fn ghost_hover_paints_an_overlay_and_link_hover_underlines_the_label(cx: &mut TestAppContext) {
    let (_form, cx) = cx.add_window_view(|_, _| Actions::default());
    let colors = theme(false);
    let ghost = cx.debug_bounds("trailing").unwrap().center();
    let link = cx.debug_bounds("link").unwrap().center();
    let painted = |window: &mut Window, _: &mut gpui::App| {
        window
            .painted_quads()
            .iter()
            .any(|q| q.background == colors.hover.into())
    };
    assert!(!cx.update(painted));
    cx.simulate_mouse_move(ghost, None, Modifiers::default());
    assert!(cx.update(painted));
    assert!(cx.update(|window, _| window.painted_underlines().is_empty()));
    cx.simulate_mouse_move(link, None, Modifiers::default());
    assert!(!cx.update(painted));
    assert!(!cx.update(|window, _| window.painted_underlines().is_empty()));
}

#[gpui::test]
fn disabled_primary_composites_the_surface_once_in_both_schemes(cx: &mut TestAppContext) {
    struct Disabled(bool);
    impl Render for Disabled {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Controls::new(theme(self.0)).disabled(true).button(
                "save",
                "Save",
                ButtonKind::Primary,
                |_, _, _| {},
            )
        }
    }
    for dark in [false, true] {
        let (_, cx) = cx.add_window_view(|_, _| Disabled(dark));
        let t = theme(dark);
        let stop = |color: gpui::Hsla, position| {
            gpui::linear_color_stop(t.bg.blend(color.opacity(theme::DISABLED)), position)
        };
        let surface = gpui::linear_gradient(180., stop(t.primary_top, 0.), stop(t.accent, 1.));
        cx.update(|window, _| {
            assert!(
                window
                    .painted_quads()
                    .into_iter()
                    .any(|quad| quad.background == surface)
            );
        });
    }
}
