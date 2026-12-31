#![cfg(test)]

use std::time::Duration;

use gpui::{
    Anchor, Bounds, Context, Entity, FocusHandle, Modifiers, Pixels, Point, Render, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    HoverCard, Menu, Panel, Popup,
    dropdown::{Dropdown, Row},
    hover_card::Model,
    theme,
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct People {
    card: Model,
    names: [FocusHandle; 2],
    link: FocusHandle,
    after: FocusHandle,
    menu: Dropdown,
    popover: Popup,
    side: Anchor,
    motion: f32,
    links: bool,
    shown: bool,
    tall: bool,
    disabled: bool,
}

impl People {
    fn new(cx: &Context<Self>) -> Self {
        let stop = || cx.focus_handle().tab_stop(true);
        Self {
            card: Model::new("card", cx),
            names: [stop(), stop()],
            link: stop(),
            after: stop(),
            menu: Dropdown::new("more", vec![Row::item("Follow"), Row::item("Mute")], cx),
            popover: Popup::popover("pop", cx),
            side: Anchor::BottomCenter,
            motion: 0.,
            links: true,
            shown: true,
            tall: false,
            disabled: false,
        }
    }

    fn name(
        &self,
        at: usize,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let t = theme(false).with_motion_scale(self.motion);
        let trigger = div()
            .id(key)
            .debug_selector(|| key.into())
            .w(px(80.))
            .h(px(20.))
            .flex_none()
            .track_focus(&self.names[at]);
        let content = div()
            .h(px(if self.tall { 900. } else { 100. }))
            .child(key)
            .when(self.links, |el| {
                let link = div()
                    .id("link")
                    .debug_selector(|| "link".into())
                    .size(px(20.))
                    .track_focus(&self.link);
                let menu = Menu::new(t, "More").build(&self.menu, |_, _, _| {}, window, cx);
                el.child(link).child(menu)
            });
        HoverCard::new(t, key, key)
            .side(self.side)
            .disabled(self.disabled)
            .build(trigger, content, &self.card, window, cx)
    }
}

impl Render for People {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ada = self.name(0, "ada", window, cx);
        let grace = self.shown.then(|| self.name(1, "grace", window, cx));
        let t = theme(false).with_motion_scale(self.motion);
        let after = div()
            .id("after")
            .debug_selector(|| "after".into())
            .size(px(20.))
            .track_focus(&self.after);
        let popover = Panel::new(t, "Team", "Team", "People", "Done")
            .content(div().children(grace))
            .build(&self.popover.clone(), window, cx);
        div()
            .size_full()
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            })
            .p(px(100.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(60.))
            .child(ada)
            .child(after)
            .child(popover)
    }
}

type View = Entity<People>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| People::new(cx));
    cx.simulate_resize(size(px(700.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(name)
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.run_until_parked();
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

fn shown(view: &View, cx: &VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.card.active().map(|key| key.to_string()))
}

fn focused(view: &View, cx: &mut VisualTestContext, get: fn(&People) -> &FocusHandle) -> bool {
    cx.update(|window, cx| get(view.read(cx)).is_focused(window))
}

fn keyboard(view: &View, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("a");
    cx.update(|window, cx| {
        let name = view.read(cx).names[0].clone();
        name.focus(window, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn it_opens_after_a_rest_and_stays_open_on_the_way_to_the_card(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let trigger = bounds(cx, "ada").unwrap();
    hover(cx, trigger.center());
    wait(cx, 500);
    assert_eq!(shown(&view, cx), None);
    wait(cx, 200);
    assert_eq!(shown(&view, cx).as_deref(), Some("ada"));
    let card = bounds(cx, "card").unwrap();
    assert_eq!(card.top(), trigger.bottom() + px(4.));
    assert_eq!(card.size.width, px(256.));
    hover(cx, trigger.center() + point(px(0.), px(11.)));
    hover(cx, card.center());
    wait(cx, 2_000);
    assert!(shown(&view, cx).is_some(), "it stays open over the card");
    hover(cx, point(px(650.), px(20.)));
    wait(cx, 200);
    assert!(shown(&view, cx).is_some());
    wait(cx, 200);
    assert_eq!(shown(&view, cx), None);
    hover(cx, trigger.center());
    wait(cx, 300);
    hover(cx, point(px(650.), px(20.)));
    wait(cx, 1_000);
    assert_eq!(shown(&view, cx), None, "it only opens under a rest");
}

#[gpui::test]
fn keyboard_focus_opens_it_and_tab_goes_through_its_links(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(|window, cx| {
        window.blur(cx);
    });
    keyboard(&view, cx);
    wait(cx, 700);
    assert_eq!(shown(&view, cx).as_deref(), Some("ada"));
    cx.simulate_keystrokes("tab");
    assert!(focused(&view, cx, |v| &v.link));
    wait(cx, 1_000);
    assert!(shown(&view, cx).is_some(), "focus in the card holds it");
    cx.simulate_keystrokes("shift-tab");
    assert!(focused(&view, cx, |v| &v.names[0]));
    cx.simulate_keystrokes("tab tab");
    assert!(shown(&view, cx).is_some(), "the menu in the card");
    cx.simulate_keystrokes("tab");
    assert!(focused(&view, cx, |v| &v.after), "then what follows");
    wait(cx, 400);
    assert_eq!(shown(&view, cx), None);
}

#[gpui::test]
fn escape_closes_it_and_returns_focus_to_the_trigger(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    keyboard(&view, cx);
    wait(cx, 700);
    cx.simulate_keystrokes("tab escape");
    assert_eq!(shown(&view, cx), None);
    assert!(focused(&view, cx, |v| &v.names[0]));
    wait(cx, 2_000);
    assert_eq!(shown(&view, cx), None, "it stays closed");
    let trigger = bounds(cx, "ada").unwrap().center();
    hover(cx, trigger);
    wait(cx, 700);
    cx.simulate_keystrokes("escape");
    hover(cx, trigger + point(px(3.), px(0.)));
    wait(cx, 700);
    assert_eq!(shown(&view, cx), None, "until the pointer comes back");
    hover(cx, point(px(650.), px(20.)));
    hover(cx, trigger);
    wait(cx, 700);
    assert!(shown(&view, cx).is_some());
}

#[gpui::test]
fn a_press_elsewhere_closes_it_but_a_menu_from_the_card_does_not(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let at = bounds(cx, "ada").unwrap().center();
    hover(cx, at);
    wait(cx, 700);
    let more = bounds(cx, "more").unwrap().center();
    hover(cx, more);
    cx.simulate_click(more, Modifiers::default());
    cx.run_until_parked();
    let row = bounds(cx, "more:item:0:1").unwrap().center();
    assert!(!bounds(cx, "card").unwrap().contains(&row));
    hover(cx, row);
    wait(cx, 1_000);
    assert!(shown(&view, cx).is_some());
    cx.simulate_click(row, Modifiers::default());
    cx.run_until_parked();
    assert!(shown(&view, cx).is_some());
    cx.simulate_click(point(px(650.), px(20.)), Modifiers::default());
    assert_eq!(shown(&view, cx), None);
}

#[gpui::test]
fn it_opens_inside_a_popover_without_closing_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let popover = view.read_with(cx, |v, _| v.popover.clone());
    cx.update(|window, cx| popover.open(window, cx));
    cx.run_until_parked();
    let at = bounds(cx, "grace").unwrap().center();
    hover(cx, at);
    wait(cx, 700);
    assert_eq!(shown(&view, cx).as_deref(), Some("grace"));
    let link = bounds(cx, "link").unwrap().center();
    hover(cx, link);
    cx.simulate_click(link, Modifiers::default());
    cx.run_until_parked();
    assert!(popover.is_open() && shown(&view, cx).is_some());
    assert!(focused(&view, cx, |v| &v.link));
    cx.simulate_keystrokes("escape");
    assert!(popover.is_open(), "Escape closes one layer");
    assert_eq!(shown(&view, cx), None);
    cx.simulate_keystrokes("escape");
    assert!(!popover.is_open());
}

#[gpui::test]
fn it_flips_scrolls_and_closes_with_its_trigger(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |v, cx| {
        v.tall = true;
        v.side = Anchor::TopCenter;
        cx.notify();
    });
    cx.simulate_resize(size(px(320.), px(300.)));
    cx.run_until_parked();
    let trigger = bounds(cx, "ada").unwrap();
    hover(cx, trigger.center());
    wait(cx, 700);
    let card = bounds(cx, "card").unwrap();
    assert!(card.top() >= trigger.bottom(), "there is more room below");
    assert_eq!(card.bottom(), px(292.));
    assert!(card.left() >= px(8.) && card.right() <= px(312.));
    let popover = view.read_with(cx, |v, _| v.popover.clone());
    cx.update(|window, cx| popover.open(window, cx));
    cx.run_until_parked();
    let card = view.read_with(cx, |v, _| v.card.clone());
    cx.update(|window, cx| card.open("grace", window, cx));
    cx.run_until_parked();
    assert_eq!(shown(&view, cx).as_deref(), Some("grace"));
    view.update(cx, |v, cx| {
        v.shown = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(shown(&view, cx), None);
}

#[gpui::test]
fn it_fades_and_jumps_without_motion(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let card = view.read_with(cx, |v, _| v.card.clone());
    cx.update(|window, cx| card.open("ada", window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| card.close(leno_gpui_ui::primitives::Reason::Imperative, window, cx));
    cx.run_until_parked();
    assert!(bounds(cx, "card").is_none());
    view.update(cx, |v, cx| {
        v.motion = 1.;
        cx.notify();
    });
    cx.update(|window, cx| card.open("ada", window, cx));
    cx.run_until_parked();
    wait(cx, 500);
    cx.update(Window::simulate_next_frame);
    cx.update(|window, cx| card.close(leno_gpui_ui::primitives::Reason::Imperative, window, cx));
    cx.run_until_parked();
    assert!(bounds(cx, "card").is_some(), "it fades out");
    wait(cx, 500);
    cx.update(Window::simulate_next_frame);
    cx.run_until_parked();
    assert!(bounds(cx, "card").is_none());
}

#[gpui::test]
fn escape_closes_a_menu_before_the_card_it_came_from(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let at = bounds(cx, "ada").unwrap().center();
    hover(cx, at);
    wait(cx, 700);
    let more = bounds(cx, "more").unwrap().center();
    hover(cx, more);
    cx.simulate_click(more, Modifiers::default());
    cx.run_until_parked();
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    assert!(menu.is_open());
    cx.simulate_keystrokes("escape");
    assert!(!menu.is_open());
    assert!(shown(&view, cx).is_some());
    cx.simulate_keystrokes("escape");
    assert_eq!(shown(&view, cx), None);
}

#[gpui::test]
fn a_disabled_card_stays_closed_and_closes(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let disable = |cx: &mut VisualTestContext, disabled| {
        view.update(cx, |v, cx| {
            v.disabled = disabled;
            cx.notify();
        });
        cx.run_until_parked();
    };
    let trigger = bounds(cx, "ada").unwrap();
    hover(cx, trigger.center());
    wait(cx, 700);
    assert!(shown(&view, cx).is_some());
    disable(cx, true);
    assert_eq!(shown(&view, cx), None);
    assert_eq!(bounds(cx, "ada"), Some(trigger), "the layout stays");
    hover(cx, point(px(650.), px(20.)));
    hover(cx, trigger.center());
    wait(cx, 700);
    keyboard(&view, cx);
    wait(cx, 700);
    assert_eq!(shown(&view, cx), None);
    disable(cx, false);
    hover(cx, point(px(650.), px(20.)));
    hover(cx, trigger.center());
    wait(cx, 700);
    assert!(shown(&view, cx).is_some());
}

#[gpui::test]
fn escape_closes_each_card_it_meets(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let card = view.read_with(cx, |v, _| v.card.clone());
    for _ in 0..4 {
        cx.update(|window, cx| card.open("ada", window, cx));
        cx.run_until_parked();
        assert!(shown(&view, cx).is_some());
        // No key-up arrives.
        cx.simulate_keystrokes("escape");
        assert_eq!(shown(&view, cx), None);
        wait(cx, 100);
    }
}
