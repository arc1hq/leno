#![cfg(test)]

use gpui::{Context, TestAppContext, Window, div, prelude::*, px};
use leno_gpui::choices::{Checked, Status, button, button_group, checkbox, switch};

struct Fixture;

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let face = |name: &'static str| div().id(name).aria_label(name).size(px(24.));
        let group = button_group(face("actions")).child(button(
            face("Save"),
            Status::Enabled,
            |_, _, _| {},
        ));
        div()
            .flex()
            .flex_col()
            .child(group)
            .child(checkbox(
                face("All"),
                Checked::Mixed,
                Status::Enabled,
                |_, _, _| {},
            ))
            .child(switch(face("Auto"), true, Status::ReadOnly, |_, _, _| {}))
    }
}

#[gpui::test]
fn unstyled_controls_expose_accessible_names_and_states(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Fixture);
    cx.simulate_accessibility_activation();
    let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
    let nodes = json["nodes"].as_object().unwrap();
    let aria = |name: &str| {
        nodes
            .values()
            .map(|node| &node["aria"])
            .find(|node| node["label"] == name)
            .unwrap()
    };
    assert_eq!(aria("actions")["role"], "Group");
    assert_eq!(aria("Save")["role"], "Button");
    assert_eq!(aria("All")["role"], "CheckBox");
    assert_eq!(aria("All")["toggled"], "Mixed");
    assert_eq!(aria("Auto")["role"], "Switch");
    assert_eq!(aria("Auto")["toggled"], "True");
    assert_eq!(aria("Auto")["on_action"], serde_json::json!(["Focus"]));
    assert_eq!(aria("Auto")["description"], "Read only");
    for label in ["Save", "All"] {
        assert!(
            aria(label)["on_action"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s == "Click")
        );
    }
}
