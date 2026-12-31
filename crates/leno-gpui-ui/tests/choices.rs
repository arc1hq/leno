#![cfg(test)]

use gpui::{
    Context, KeyUpEvent, Keystroke, Modifiers, MouseButton, SharedString, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px,
};
use leno_gpui_ui::{ButtonKind, Checked, Controls, RadioGroup, Status, theme};

struct Form {
    presses: usize,
    checked: Checked,
    autosave: bool,
    format: SharedString,
    status: Status,
    disable_group: bool,
    host_keys: Vec<String>,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            presses: 0,
            checked: Checked::Mixed,
            autosave: false,
            format: "text".into(),
            status: Status::Enabled,
            disable_group: false,
            host_keys: Vec::new(),
        }
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(false);
        let controls = Controls::new(theme).status(self.status);
        let button = |label: &'static str, disabled| {
            let buttons = if disabled {
                controls.disabled(true)
            } else {
                controls
            };
            buttons
                .button(
                    label,
                    label,
                    ButtonKind::Outline,
                    cx.listener(|form, _, _, _| form.presses += 1),
                )
                .debug_selector(|| label.into())
        };
        let group = controls.disabled(self.disable_group).button_group(
            "actions",
            "Actions",
            [button("Save", false), button("Export", true)],
        );
        let check = controls
            .checkbox(
                "all",
                "All files",
                self.checked,
                cx.listener(|form, checked: &bool, _, cx| {
                    form.checked = (*checked).into();
                    cx.notify();
                }),
            )
            .debug_selector(|| "check".into());
        let switch = controls
            .switch(
                "auto",
                "Auto-save",
                self.autosave,
                cx.listener(|form, on, _, cx| {
                    form.autosave = *on;
                    cx.notify();
                }),
            )
            .debug_selector(|| "switch".into());
        let radios = RadioGroup::new("format", "Format")
            .option("text", "Text")
            .option_enabled("pdf", "PDF", false)
            .option("zip", "ZIP")
            .build(
                theme,
                &self.format,
                cx.listener(|form, key, _, cx| {
                    form.format.clone_from(key);
                    cx.notify();
                }),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .on_key_down(cx.listener(|this, key: &gpui::KeyDownEvent, _, _| {
                this.host_keys.push(key.keystroke.key.clone());
            }))
            .child(group)
            .child(check)
            .child(switch)
            .child(radios)
    }
}

fn release(cx: &mut VisualTestContext, key: &str) {
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.simulate_event(KeyUpEvent { keystroke });
}

fn next(cx: &mut VisualTestContext) {
    cx.update(Window::focus_next);
    cx.run_until_parked();
}

#[gpui::test]
fn group_keeps_its_seam_and_skips_disabled_buttons(cx: &mut TestAppContext) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    let save = cx.debug_bounds("Save").unwrap();
    let export = cx.debug_bounds("Export").unwrap();
    assert_eq!(save.right() + px(1.), export.left());
    cx.simulate_mouse_down(save.center(), MouseButton::Left, Modifiers::default());
    assert_eq!(cx.debug_bounds("Save"), Some(save));
    cx.simulate_mouse_up(export.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_click(export.center(), Modifiers::default());
    assert_eq!(form.read_with(cx, |form, _| form.presses), 0);
    cx.simulate_click(save.center(), Modifiers::default());
    cx.simulate_keystrokes("enter");
    release(cx, "enter");
    assert_eq!(form.read_with(cx, |form, _| form.presses), 2);
    next(cx);
    cx.simulate_keystrokes("space");
    release(cx, "space");
    assert_eq!(form.read_with(cx, |form, _| form.checked), Checked::On);
}

#[gpui::test]
fn clicking_labels_toggles_but_trailing_space_is_inert(cx: &mut TestAppContext) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    for name in ["switch", "check"] {
        let bounds = cx.debug_bounds(name).unwrap();
        let y = bounds.center().y;
        cx.simulate_click(point(bounds.right() + px(2.), y), Modifiers::default());
        assert_eq!(
            form.read_with(cx, |form, _| (form.checked, form.autosave)),
            (Checked::Mixed, name == "check")
        );
        cx.simulate_click(point(bounds.right() - px(2.), y), Modifiers::default());
    }
    assert_eq!(
        form.read_with(cx, |form, _| (form.checked, form.autosave)),
        (Checked::On, true)
    );
}

#[gpui::test]
fn focus_transfer_cancels_pending_activation_and_unavailable_controls_ignore_clicks(
    cx: &mut TestAppContext,
) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    next(cx);
    cx.simulate_keystrokes("space");
    next(cx);
    release(cx, "space");
    assert_eq!(
        form.read_with(cx, |form, _| (form.presses, form.checked)),
        (0, Checked::Mixed)
    );
    for status in [
        Status::Disabled,
        Status::Busy,
        Status::Unavailable,
        Status::ReadOnly,
    ] {
        form.update(cx, |form, cx| {
            form.status = status;
            cx.notify();
        });
        cx.run_until_parked();
        for name in ["Save", "check", "switch"] {
            let pos = cx.debug_bounds(name).unwrap().center();
            cx.simulate_click(pos, Modifiers::default());
            cx.simulate_keystrokes("enter");
            release(cx, "enter");
        }
        assert_eq!(
            form.read_with(cx, |form, _| (form.presses, form.checked, form.autosave)),
            (0, Checked::Mixed, false)
        );
    }
}

#[gpui::test]
fn a_radio_group_uses_both_axes_and_one_stop(cx: &mut TestAppContext) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    for _ in 0..4 {
        next(cx);
    }
    for (key, expected) in [
        ("down", "zip"),
        ("right", "text"),
        ("up", "zip"),
        ("home", "text"),
        ("end", "zip"),
    ] {
        cx.simulate_keystrokes(key);
        assert_eq!(
            form.read_with(cx, |form, _| form.format.clone()).as_ref(),
            expected
        );
    }
    next(cx);
    cx.simulate_keystrokes("enter");
    release(cx, "enter");
    assert_eq!(form.read_with(cx, |form, _| form.presses), 1);
}

#[gpui::test]
fn hovering_a_label_changes_only_its_own_mark_and_leaving_restores_it(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Form::default());
    let colors = theme(false);
    let painted = |cx: &mut VisualTestContext, color: gpui::Hsla| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .any(|q| q.background == color.into())
        })
    };
    assert!(painted(cx, colors.well));
    assert!(painted(cx, colors.accent));
    let switch = cx.debug_bounds("switch").unwrap();
    let check = cx.debug_bounds("check").unwrap();
    let hover = |cx: &mut VisualTestContext, position| {
        cx.simulate_mouse_move(position, None, Modifiers::default());
    };
    hover(cx, point(switch.right() - px(2.), switch.center().y));
    assert!(painted(cx, colors.well_hover));
    assert!(!painted(cx, colors.accent_hover));
    hover(cx, point(check.right() - px(2.), check.center().y));
    assert!(painted(cx, colors.accent_hover));
    assert!(!painted(cx, colors.well_hover));
    hover(cx, point(check.right() + px(2.), check.center().y));
    assert!(!painted(cx, colors.accent_hover));
    assert!(painted(cx, colors.accent));
}

#[gpui::test]
fn leading_glyph_and_label_share_one_action_and_press_does_not_shift_the_glyph(
    cx: &mut TestAppContext,
) {
    struct Add(usize);
    impl Render for Add {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let icon = div().size(px(14.)).debug_selector(|| "plus".into());
            let add = Controls::new(theme(false))
                .button_with_icon(
                    "add",
                    "Add item",
                    ButtonKind::Primary,
                    icon,
                    cx.listener(|counter, _, _, _| counter.0 += 1),
                )
                .debug_selector(|| "add".into());
            div().flex().child(add)
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| Add(0));
    let bounds = cx.debug_bounds("add").unwrap();
    let icon = cx.debug_bounds("plus").unwrap();
    assert!(icon.right() < bounds.center().x);
    let paint = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .into_iter()
                .map(|q| q.background)
                .collect::<Vec<_>>()
        })
    };
    cx.simulate_mouse_move(icon.center(), None, Modifiers::default());
    let hovered = paint(cx);
    cx.simulate_mouse_down(icon.center(), MouseButton::Left, Modifiers::default());
    let pressed = paint(cx);
    assert_ne!(pressed, hovered);
    let colors = ButtonKind::Primary.colors(&theme(false));
    let stop = |color: gpui::Hsla, position| {
        gpui::linear_color_stop(color.blend(colors.hover).blend(colors.hover), position)
    };
    assert!(pressed.contains(&gpui::linear_gradient(
        180.,
        stop(colors.top, 0.),
        stop(colors.bottom, 1.),
    )));
    assert_eq!(cx.debug_bounds("plus"), Some(icon));
    cx.simulate_mouse_up(icon.center(), MouseButton::Left, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    assert_eq!(view.read_with(cx, |s, _| s.0), 2);
}

#[gpui::test]
fn disabling_the_group_blocks_already_bound_actions_and_skips_their_tab_stops(
    cx: &mut TestAppContext,
) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    let position = cx.debug_bounds("Save").unwrap().center();
    next(cx);
    cx.simulate_keystrokes("space");
    form.update(cx, |form, cx| {
        form.disable_group = true;
        cx.notify();
    });
    cx.run_until_parked();
    release(cx, "space");
    cx.simulate_keystrokes("enter");
    release(cx, "enter");
    cx.simulate_click(position, Modifiers::default());
    assert_eq!(form.read_with(cx, |s, _| s.presses), 0);
    cx.update(Window::blur);
    next(cx);
    cx.simulate_keystrokes("space");
    release(cx, "space");
    assert_eq!(form.read_with(cx, |s, _| s.checked), Checked::On);
    form.update(cx, |form, cx| {
        form.disable_group = false;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_click(position, Modifiers::default());
    assert_eq!(form.read_with(cx, |s, _| s.presses), 1);
}

#[gpui::test]
fn return_reaches_the_host_for_boolean_fields_but_not_for_busy_buttons(cx: &mut TestAppContext) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    next(cx);
    cx.simulate_keystrokes("enter");
    release(cx, "enter");
    assert_eq!(form.read_with(cx, |s, _| s.presses), 1);
    for status in [Status::Busy, Status::Unavailable] {
        form.update(cx, |form, cx| {
            form.status = status;
            cx.notify();
        });
        cx.run_until_parked();
        for key in ["enter", "space"] {
            cx.simulate_keystrokes(key);
            release(cx, key);
        }
    }
    assert_eq!(form.read_with(cx, |s, _| s.presses), 1);
    assert!(form.read_with(cx, |s, _| s.host_keys.is_empty()));
    form.update(cx, |form, cx| {
        form.status = Status::Enabled;
        cx.notify();
    });
    cx.run_until_parked();
    for _ in 0..2 {
        next(cx);
        cx.simulate_keystrokes("enter");
        release(cx, "enter");
    }
    assert_eq!(
        form.read_with(cx, |s, _| s.host_keys.clone()),
        ["enter", "enter"]
    );
    assert_eq!(
        form.read_with(cx, |s, _| (s.checked, s.autosave)),
        (Checked::Mixed, false)
    );
}

#[gpui::test]
fn switch_motion_reverses_from_the_presented_thumb_and_honors_reduced_motion(
    cx: &mut TestAppContext,
) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    let switch = cx.debug_bounds("switch").unwrap();
    let d = theme(false).sizes().choice;
    let diameter = d.track_height - 2.;
    let travel = d.track_width - d.track_height;
    let thumb = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let rect = window
                .painted_quads()
                .into_iter()
                .map(|q| q.bounds)
                .find(|bounds| {
                    bounds.origin.y.0 >= f32::from(switch.top()) * scale
                        && bounds.origin.y.0 < f32::from(switch.bottom()) * scale
                        && (bounds.size.width.0 - diameter * scale).abs() < 0.5
                        && (bounds.size.height.0 - diameter * scale).abs() < 0.5
                })
                .unwrap();
            rect.origin.x.0 / scale
        })
    };
    let advance = |cx: &mut VisualTestContext, ms| {
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(ms));
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    };
    let initial = thumb(cx);
    cx.simulate_click(switch.center(), Modifiers::default());
    advance(cx, 40);
    let moving = thumb(cx);
    assert!(moving > initial && moving < initial + travel);
    cx.simulate_click(switch.center(), Modifiers::default());
    assert!((moving - thumb(cx)).abs() < 0.5);
    advance(cx, 480);
    assert!((initial - thumb(cx)).abs() < 0.5);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_click(switch.center(), Modifiers::default());
    assert!(form.read_with(cx, |s, _| s.autosave));
    assert!((initial + travel - thumb(cx)).abs() < 0.5);
}

#[gpui::test]
fn a_selected_radio_keeps_its_idle_fill_on_hover(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Form::default());
    let switch = cx.debug_bounds("switch").unwrap();
    let selected = cx.update(|window, _| {
        let scale = window.scale_factor();
        let mark = window
            .painted_quads()
            .into_iter()
            .find(|q| {
                q.bounds.origin.y.0 > f32::from(switch.bottom()) * scale
                    && q.background == theme(false).accent.into()
            })
            .unwrap()
            .bounds
            .center();
        point(px(mark.x.0 / scale), px(mark.y.0 / scale))
    });
    cx.simulate_mouse_move(selected, None, Modifiers::default());
    cx.update(|window, _| {
        let colors = theme(false);
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|q| q.background == colors.accent.into())
        );
        assert!(
            !window
                .painted_quads()
                .iter()
                .any(|q| q.background == colors.accent_hover.into())
        );
    });
}

#[gpui::test]
fn the_group_divider_keeps_its_width_and_color_when_a_member_disables(cx: &mut TestAppContext) {
    let (form, cx) = cx.add_window_view(|_, _| Form::default());
    for status in [Status::Enabled, Status::Disabled] {
        form.update(cx, |form, cx| {
            form.status = status;
            cx.notify();
        });
        cx.run_until_parked();
        let left = cx.debug_bounds("Save").unwrap();
        let right = cx.debug_bounds("Export").unwrap();
        let edge = theme(false).key_edge;
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let dividers = window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == edge.into())
                .map(|quad| quad.bounds.map(|v| px(v.0 / scale)))
                .collect::<Vec<_>>();
            assert_eq!(dividers.len(), 1);
            assert_eq!(dividers[0].size.width, px(1.));
            assert_eq!(dividers[0].size.height, left.size.height);
            assert_eq!(dividers[0].left(), left.right());
            assert_eq!(dividers[0].right(), right.left());
        });
    }
}
