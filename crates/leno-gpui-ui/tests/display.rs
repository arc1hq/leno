#![cfg(test)]

use std::{sync::Arc, time::Duration};

use gpui::{
    Bounds, Context, ImageCacheError, ImageSource, Pixels, Render, RenderImage, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    Avatar, AvatarGroup, AvatarSize, Badge, Kbd, Separator, Skeleton, Spinner, Theme, theme,
};

type Draw = fn(Theme) -> gpui::AnyElement;

struct Page {
    style: Theme,
    draw: Draw,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.draw)(self.style))
    }
}

fn open<'a>(cx: &'a mut TestAppContext, style: &Theme, draw: Draw) -> &'a mut VisualTestContext {
    let (_, cx) = cx.add_window_view(|_, _| Page {
        style: *style,
        draw,
    });
    cx.simulate_resize(size(px(480.), px(320.)));
    cx.run_until_parked();
    cx
}

fn rect(cx: &mut VisualTestContext, key: &'static str) -> Bounds<Pixels> {
    let bounds = cx.debug_bounds(key);
    assert!(bounds.is_some(), "{key} is missing");
    bounds.unwrap_or_default()
}

fn heard(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
        .split_whitespace()
        .collect()
}

/// How many more frames are asked for after a while.
fn frames(cx: &mut VisualTestContext) -> usize {
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    }
    cx.update(Window::simulate_next_frame)
}

/// The boxes painted in one color, from top to bottom. GPUI splits a rounded box
/// into several quads with the same bounds.
fn painted(cx: &mut VisualTestContext, color: gpui::Hsla) -> Vec<Bounds<f32>> {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window.painted_quads().into_iter();
        let mut found: Vec<_> = quads
            .filter(|quad| quad.background == color.into())
            .map(|quad| quad.bounds.map(|side| side.0 / scale))
            .collect();
        found.sort_by(|a, b| a.origin.y.total_cmp(&b.origin.y));
        found.dedup();
        found
    })
}

#[gpui::test]
fn separators_fill_their_axis_and_names_reach_assistive_technology(cx: &mut TestAppContext) {
    let cx = open(cx, &theme(false), |t| {
        let row = div()
            .flex()
            .h(px(30.))
            .child(div().w(px(20.)))
            .child(Separator::vertical(t).build())
            .child(div().w(px(20.)));
        div()
            .w(px(200.))
            .child(Separator::horizontal(t).build())
            .child(row)
            .child(Badge::new(t, "Paid").build())
            .child(Kbd::new(t, &["⌘", "K"]).build())
            .child(Kbd::new(t, &["⌘", "K"]).label("Command K").build())
            .child(Spinner::new(t).label("Loading").build("named"))
            .child(Spinner::new(t).build("silent"))
            .child(Skeleton::text(t, 2).build("lines"))
            .into_any_element()
    });
    let lines = painted(cx, theme(false).border);
    let has = |x: f32, y: f32, w: f32, h: f32| {
        lines.contains(&Bounds::new(gpui::point(x, y), size(w, h)))
    };
    assert!(has(0., 0., 200., 1.) && has(20., 1., 1., 30.), "{lines:?}");
    let heard = heard(cx);
    for node in [
        r#""role":"Splitter","orientation":"Horizontal""#,
        r#""role":"Splitter","orientation":"Vertical""#,
        r#""role":"Label","label":"Paid""#,
        r#""role":"Label","label":"⌘K""#,
        r#""role":"Label","label":"CommandK""#,
        r#""role":"Status","label":"Loading""#,
    ] {
        assert_eq!(heard.matches(node).count(), 1, "{node} {heard}");
    }
    // The page's window is the only other node.
    assert_eq!(heard.matches("\"role\"").count(), 7, "{heard}");
}

fn badge(t: &Theme, rtl: bool) -> gpui::AnyElement {
    let badge = Badge::new(*t, "Paid").icon(div()).rtl(rtl).build();
    div()
        .flex()
        .child(badge.debug_selector(|| "badge".into()))
        .into_any_element()
}

#[gpui::test]
fn a_badge_shortens_the_padding_beside_its_icon_in_both_directions(cx: &mut TestAppContext) {
    let m = theme(false).metrics.badge;
    let parts = |cx: &mut VisualTestContext| {
        ["badge", "badge-icon", "badge-label"].map(|key| rect(cx, key))
    };
    let [all, icon, label] = parts(open(cx, &theme(false), |t| badge(&t, false)));
    assert_eq!(all.size.height, px(m.height));
    assert_eq!(icon.left() - all.left(), px(m.icon_padding));
    assert_eq!(label.left() - icon.right(), px(m.gap));
    assert_eq!(all.right() - label.right(), px(m.padding));
    let [all, icon, label] = parts(open(cx, &theme(false), |t| badge(&t, true)));
    assert_eq!(all.right() - icon.right(), px(m.icon_padding));
    assert_eq!(icon.left() - label.right(), px(m.gap));
    assert_eq!(label.left() - all.left(), px(m.padding));
}

#[gpui::test]
fn every_keycap_is_at_least_square(cx: &mut TestAppContext) {
    let m = theme(false).metrics.kbd;
    let cx = open(cx, &theme(false), |t| {
        Kbd::new(t, &["K", "Backspace"]).build().into_any_element()
    });
    let (short, long) = (rect(cx, "key-0"), rect(cx, "key-1"));
    assert_eq!(short.size, size(px(m.height), px(m.height)));
    assert!(long.size.width > px(m.height));
    assert_eq!(long.left() - short.right(), px(m.gap));
}

#[gpui::test]
fn skeleton_lines_shimmer_in_step_and_only_pulse_without_motion(cx: &mut TestAppContext) {
    let draw: Draw = |t| {
        div()
            .w(px(200.))
            .child(Skeleton::text(t, 2).build("lines"))
            .into_any_element()
    };
    let bones = |cx: &mut VisualTestContext| painted(cx, theme(false).soft);
    let wait = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_millis(900));
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    };
    let gradients = |cx: &mut VisualTestContext| {
        let quads = cx.update(|window, _| window.painted_quads());
        let sheen = quads
            .iter()
            .filter(|quad| quad.background.as_solid().is_none());
        sheen.count()
    };

    let moving = open(cx, &theme(false), draw);
    let widths: Vec<_> = bones(moving).iter().map(|b| b.size.width).collect();
    assert_eq!(widths, [200., 120.]);
    wait(moving);
    assert!(gradients(moving) > 0);

    let still = open(cx, &theme(false).with_motion_scale(0.), draw);
    let fills = |cx: &mut VisualTestContext| -> Vec<_> {
        let quads = cx.update(|window, _| window.painted_quads());
        let fills = quads.iter().map(|quad| (quad.bounds, quad.background));
        fills.collect()
    };
    let before = fills(still);
    wait(still);
    let after = fills(still);
    // The fill dims where it is, and nothing crosses it.
    assert_eq!(gradients(still), 0);
    assert_eq!(before.len(), after.len());
    for (old, new) in before.iter().zip(&after) {
        assert_eq!(old.0, new.0);
        assert_ne!(old.1, new.1);
    }
}

#[gpui::test]
fn a_spinner_turns_only_while_motion_is_on(cx: &mut TestAppContext) {
    for (scale, reduce) in [(1., false), (0., false), (1., true)] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let style = theme(false).with_motion_scale(scale);
        let cx = open(cx, &style, |t| {
            Spinner::new(t).build("spinner").into_any_element()
        });
        assert_eq!(frames(cx) > 0, scale > 0. && !reduce, "{scale} {reduce}");
    }
}

fn failed() -> ImageSource {
    ImageSource::from(|_: &mut Window, _: &mut gpui::App| {
        Some(Err(ImageCacheError::Asset("missing".into())))
    })
}

#[gpui::test]
fn initials_stand_in_only_for_a_picture_that_fails(cx: &mut TestAppContext) {
    let cx = open(cx, &theme(false), |t| {
        Avatar::new(t, "Ada Lovelace")
            .image(failed())
            .badge(t.success, "Online")
            .build()
            .into_any_element()
    });
    let side = px(theme(false).metrics.avatar.md.size);
    assert_eq!(rect(cx, "avatar-fallback").size, size(side, side));
    assert!(heard(cx).contains(r#""role":"Image","label":"AdaLovelace,Online""#));

    let cx = open(cx, &theme(false), |t| {
        let picture = Arc::new(RenderImage::new(Vec::new()));
        Avatar::new(t, "Ada Lovelace")
            .image(ImageSource::Render(picture))
            .build()
            .into_any_element()
    });
    assert_eq!(rect(cx, "avatar-image").size, size(side, side));
    assert!(cx.debug_bounds("avatar-fallback").is_none());
}

fn group(t: &Theme, rtl: bool) -> gpui::AnyElement {
    let people = ["Ada", "Alan", "Grace", "Edsger"].map(|name| Avatar::new(*t, name));
    let group = AvatarGroup::new(*t, "Team")
        .size(AvatarSize::Lg)
        .max(2)
        .rtl(rtl)
        .build(people)
        .debug_selector(|| "group".into());
    div().flex().child(group).into_any_element()
}

#[gpui::test]
fn a_group_overlaps_its_avatars_and_counts_the_rest(cx: &mut TestAppContext) {
    let avatar = theme(false).metrics.avatar;
    let width = avatar.lg.size * 3. - avatar.overlap * 2.;
    for (rtl, draw) in [
        (false, (|t| group(&t, false)) as Draw),
        (true, |t| group(&t, true)),
    ] {
        let cx = open(cx, &theme(false), draw);
        let (all, tally) = (rect(cx, "group"), rect(cx, "avatar-tally"));
        assert_eq!(all.size, size(px(width), px(avatar.lg.size)));
        if rtl {
            assert_eq!(tally.left(), all.left());
        } else {
            assert_eq!(tally.right(), all.right());
        }
        let heard = heard(cx);
        assert!(
            heard.contains(r#""role":"Image","label":"2more""#),
            "{heard}"
        );
        assert_eq!(heard.matches(r#""role":"Image""#).count(), 3);
    }
}
