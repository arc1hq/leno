#![cfg(test)]

use gpui::{Context, Focusable, TestAppContext, Window, div, prelude::*, px};
use leno_gpui::{
    menu::{Dropdown, Row, Selection, Trigger},
    select::{Field, Item, Select},
};

struct Settings {
    menu: Dropdown,
    select: Select,
    choices: Vec<Vec<usize>>,
}

impl Settings {
    fn new(cx: &Context<Self>) -> Self {
        Self {
            menu: Dropdown::new(
                "actions",
                vec![Row::submenu(
                    "View",
                    vec![Row::checkbox("Show details", false)],
                )],
                cx,
            )
            .controlled(true),
            select: Select::new("format", cx),
            choices: Vec::new(),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger =
            |label: &'static str| div().id(label).aria_label(label).w(px(120.)).h(px(28.));
        let row = || div().w(px(120.)).h(px(24.));
        let menu = self.menu.bind(
            Trigger {
                element: trigger("Actions"),
                disabled: false,
            },
            |_| div(),
            |_, _| row(),
            cx.listener(|this, event: &Selection, _, _| this.choices.push(event.path.clone())),
            window,
            cx,
        );
        let select = self.select.bind(
            Field {
                trigger: trigger("Format"),
                items: &[Item::new("a", "Text"), Item::new("b", "Markdown")],
                selected: Some("a"),
                disabled: false,
                panel: div(),
            },
            |_, _, _| row(),
            |_, _, _| {},
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .capture_key_down(|event, window, _| {
                if event.keystroke.key == "up" {
                    window.prevent_default();
                }
            })
            .child(menu)
            .child(select)
    }
}

#[gpui::test]
fn flyouts_respect_host_shortcuts(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Settings::new(cx));
    cx.update(Window::focus_next);
    cx.run_until_parked();
    cx.simulate_keystrokes("up");
    assert!(!view.read_with(cx, |s, _| s.menu.is_open()));
    cx.simulate_keystrokes("down right enter");
    assert_eq!(view.read_with(cx, |s, _| s.choices.clone()), [vec![0, 0]]);
    let menu = view.read_with(cx, |s, _| s.menu.clone());
    let checked = || {
        let rows = menu.rows();
        let leno_gpui::menu::Kind::Submenu(items) = &rows[0].kind else {
            unreachable!()
        };
        items[0].checked
    };
    assert!(!checked());
    assert!(menu.accept(&[0, 0]));
    assert!(checked());
}

#[gpui::test]
fn focused_trigger_reports_the_active_popup_row_separately_from_its_value(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Settings::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let focused = |cx: &mut gpui::VisualTestContext| {
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let tree: serde_json::Value = serde_json::from_str(&tree).unwrap();
        tree["nodes"][tree["gpui_focus"].as_str().unwrap()]["aria"].clone()
    };
    cx.simulate_keystrokes("down right");
    assert_eq!(focused(cx)["description"], "Show details");
    cx.simulate_keystrokes("escape");
    assert_eq!(focused(cx)["description"], "View");
    cx.simulate_keystrokes("escape");
    assert!(focused(cx)["description"].is_null());

    cx.update(|window, cx| view.read(cx).select.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("down down");
    let aria = focused(cx);
    assert_eq!(aria["description"], "Markdown");
    assert_eq!(aria["value"], "Text");
    cx.simulate_keystrokes("escape");
    assert!(focused(cx)["description"].is_null());
}
