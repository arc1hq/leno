#![cfg(test)]

use gpui::{
    Context, KeyUpEvent, Keystroke, SharedString, TestAppContext, Window, div, prelude::*, px,
};
use leno::behavior::roving::Orientation;
use leno_gpui::tabs::{Activation, Group};

struct Inspector {
    selected: SharedString,
    reordered: bool,
    host_keys: usize,
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = if self.reordered {
            ["b", "a", "c"]
        } else {
            ["a", "b", "c"]
        };
        let mut list = Group::tabs("pages", "Pages")
            .tab_navigation(Orientation::Vertical, Activation::Manual)
            .looping(false);
        for key in entries {
            list = list.item(key, key, true);
        }
        let host = div()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|this, _, _, _| this.host_keys += 1));
        host.child(list.bind(
            div().flex().flex_col(),
            &self.selected,
            |el, _, _| el.size(px(28.)),
            cx.listener(|this, key, _, cx| {
                this.selected.clone_from(key);
                cx.notify();
            }),
        ))
    }
}

#[gpui::test]
fn roving_preserves_focus_links_on_reorder_and_leaves_unhandled_keys_to_the_host(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| Inspector {
        selected: "a".into(),
        reordered: false,
        host_keys: 0,
    });
    cx.update(Window::focus_next);
    cx.run_until_parked();
    for key in ["right", "shift-down", "up", "down"] {
        cx.simulate_keystrokes(key);
    }
    assert_eq!(view.read_with(cx, |s, _| s.host_keys), 2);
    let focus = cx.update(|window, cx| window.focused(cx).unwrap());
    view.update(cx, |s, cx| {
        s.reordered = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.update(|window, _| focus.is_focused(window)));
    let space =
        cx.update(|_, cx| Keystroke::parse_with_os("space", cx.platform_info().os).unwrap());
    cx.simulate_keystrokes("space");
    cx.simulate_event(KeyUpEvent { keystroke: space });
    assert_eq!(view.read_with(cx, |s, _| s.selected.clone()).as_ref(), "b");
}

struct Radios;

impl Render for Radios {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Group::radios("plan", "Plan")
            .item("p", "Personal", true)
            .item("w", "Work", false)
            .item("w", "Duplicate", true)
            .bind(
                div().flex().flex_col(),
                "w",
                |el, _, _| el.size(px(32.)),
                |_, _, _| {},
            )
    }
}

#[gpui::test]
fn disabled_radio_retains_checked_state_and_leaves_the_stop_to_an_enabled_peer(
    cx: &mut TestAppContext,
) {
    let (_, cx) = cx.add_window_view(|_, _| Radios);
    cx.simulate_accessibility_activation();
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
    let nodes = json["nodes"].as_object().unwrap();
    let work = nodes
        .values()
        .map(|node| &node["aria"])
        .find(|aria| aria["label"] == "Work")
        .unwrap();
    assert_eq!(work["toggled"], "True");
    assert_eq!(work["description"], "Disabled");
    assert!(work["on_action"].is_null());
    assert!(!tree.contains("Duplicate"));
    let focused = &nodes[json["gpui_focus"].as_str().unwrap()]["aria"];
    assert_eq!(focused["label"], "Personal");
    assert_eq!(focused["role"], "RadioButton");
}
