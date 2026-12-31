#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{ButtonKind, Toolbar, theme, toolbar::Item};

#[derive(Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Format {
    bold: bool,
    log: Vec<&'static str>,
    undo_off: bool,
    share_gone: bool,
    vertical: bool,
    rtl: bool,
    disabled: bool,
    compact: bool,
}

impl Render for Format {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let bold = Item::toggle(
            "bold",
            "Bold",
            self.bold,
            cx.listener(|this, on: &bool, _, cx| {
                this.bold = *on;
                cx.notify();
            }),
        );
        let undo = Item::button(
            "undo",
            "Undo",
            cx.listener(|this, _, _, _| this.log.push("undo")),
        );
        let mut bar = Toolbar::new(t, "bar", "Formatting")
            .rtl(self.rtl)
            .disabled(self.disabled)
            .compact(self.compact)
            .group(
                "Style",
                [bold, Item::toggle("italic", "Italic", false, |_, _, _| {})],
            )
            .separator()
            .item(undo.enabled(!self.undo_off))
            .item(Item::button("redo", "Redo", |_, _, _| {}).enabled(false));
        if !self.share_gone {
            bar = bar.item(
                Item::button(
                    "share",
                    "Share",
                    cx.listener(|this, _, _, _| this.log.push("share")),
                )
                .kind(ButtonKind::Outline),
            );
        }
        if self.vertical {
            bar = bar.vertical();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(bar.build(window, cx))
            .child(div().id("after").size(px(10.)).focusable().tab_stop(true))
    }
}

type View = Entity<Format>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, _| Format::default());
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.update(|window, cx| {
        window.activate_window();
        window.focus_next(cx);
    });
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Format)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name).unwrap()
}

fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    let keystroke = Keystroke::parse("enter").unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// Press Return after some keys, and tell which control acted.
fn acts(view: &View, cx: &mut VisualTestContext, keys: &str) -> &'static str {
    cx.simulate_keystrokes(keys);
    let bold = view.read_with(cx, |v, _| v.bold);
    enter(cx);
    view.update(cx, |v, _| {
        if v.bold == bold {
            v.log.pop().unwrap_or("none")
        } else {
            "bold"
        }
    })
}

#[gpui::test]
fn arrows_home_and_end_cross_every_control_and_skip_disabled_ones(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert_eq!(acts(&view, cx, "home"), "bold");
    assert_eq!(acts(&view, cx, "right right"), "undo");
    assert_eq!(acts(&view, cx, "right"), "share", "Redo is skipped");
    assert_eq!(acts(&view, cx, "right"), "bold", "it loops");
    assert_eq!(acts(&view, cx, "end"), "share");
    assert_eq!(acts(&view, cx, "left"), "undo");
    assert_eq!(acts(&view, cx, "up down"), "undo", "the other axis is free");
    cx.update(Window::focus_next);
    cx.run_until_parked();
    assert_eq!(acts(&view, cx, "a"), "none", "one Tab stop");
    cx.update(Window::focus_prev);
    cx.run_until_parked();
    assert_eq!(acts(&view, cx, "a"), "undo", "Tab returns to it");
}

#[gpui::test]
fn focus_moves_to_a_neighbor_when_its_control_goes(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_keystrokes("home right right");
    set(&view, cx, |v| v.undo_off = true);
    assert_eq!(acts(&view, cx, "a"), "share", "the next one that is on");
    set(&view, cx, |v| v.undo_off = false);
    set(&view, cx, |v| v.share_gone = true);
    assert_eq!(acts(&view, cx, "a"), "undo", "nothing follows");
}

#[gpui::test]
fn a_press_moves_the_tab_stop_and_acts(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let share = bounds(cx, "share").center();
    cx.simulate_click(share, Modifiers::default());
    assert_eq!(view.update(cx, |v, _| v.log.pop()), Some("share"));
    assert_eq!(acts(&view, cx, "left"), "undo");
    set(&view, cx, |v| v.disabled = true);
    cx.simulate_click(share, Modifiers::default());
    assert_eq!(acts(&view, cx, "a"), "none");
}

#[gpui::test]
fn it_stacks_mirrors_and_wraps(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let bar = bounds(cx, "bar");
    let bold = bounds(cx, "bold");
    assert_eq!(bold.origin, bar.origin + point(px(4.), px(4.)));
    assert_eq!(bar.size.height, bold.size.height + px(8.));
    set(&view, cx, |v| v.compact = true);
    assert!(bounds(cx, "bar").size.height < bar.size.height);
    set(&view, cx, |v| v.rtl = true);
    assert!(bounds(cx, "bold").left() > bounds(cx, "italic").left());
    assert!(bounds(cx, "italic").left() > bounds(cx, "share").left());
    assert_eq!(acts(&view, cx, "home left left"), "undo");
    set(&view, cx, |v| {
        v.vertical = true;
        v.rtl = false;
    });
    assert_eq!(acts(&view, cx, "home down down"), "undo");
    assert_eq!(acts(&view, cx, "right"), "undo");
    assert_eq!(
        bounds(cx, "share").size.width,
        bounds(cx, "bar").size.width - px(8.)
    );
    set(&view, cx, |v| v.vertical = false);
    cx.simulate_resize(size(px(180.), px(400.)));
    cx.run_until_parked();
    let share = bounds(cx, "share");
    assert!(share.right() <= px(180.) && share.top() > bounds(cx, "bold").top());
}
