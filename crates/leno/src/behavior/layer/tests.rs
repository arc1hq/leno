use super::{Effect, Input, Landed, Layer, Layers};
use crate::Reason;

fn stack(layers: &[Layer<&'static str>]) -> Layers<&'static str> {
    let mut stack = Layers::default();
    for layer in layers {
        stack.on(Input::Open(layer.clone()));
    }
    stack
}

fn press(
    stack: &mut Layers<&'static str>,
    heard: &'static str,
    landed: Landed<&'static str>,
) -> Vec<Effect<&'static str>> {
    stack.on(Input::Outside { heard, landed })
}

fn escape(deaf: &[&'static str]) -> Input<&'static str> {
    Input::Escape {
        deaf: deaf.to_vec(),
    }
}

fn dismissed(key: &'static str, reason: Reason) -> Vec<Effect<&'static str>> {
    vec![Effect::Dismiss(key, reason)]
}

#[test]
fn escape_takes_the_newest_layer_then_the_window_root_then_nothing() {
    let mut layers = stack(&[Layer::kept("find"), Layer::transient("share")]);
    assert_eq!(
        layers.on(escape(&[])),
        [Effect::Dismiss("share", Reason::EscapeKey)]
    );
    layers.on(Input::Open(Layer::kept("panel")));
    assert_eq!(
        layers.on(escape(&["panel"])),
        [Effect::Dismiss("share", Reason::EscapeKey)],
        "a layer that does not hear this Escape lets it reach the one under it"
    );
    layers.on(Input::Close("panel"));
    layers.on(Input::Close("share"));
    assert_eq!(
        layers.on(escape(&[])),
        [Effect::Dismiss("find", Reason::EscapeKey)]
    );
    layers.on(Input::Close("find"));
    assert_eq!(layers.on(escape(&[])), [Effect::Pass]);
    layers.on(Input::Root(true));
    assert_eq!(layers.on(escape(&[])), [Effect::Root]);
    layers.on(Input::Open(Layer::transient("menu").modal(true)));
    assert_eq!(
        layers.on(escape(&[])),
        [Effect::Dismiss("menu", Reason::EscapeKey)]
    );
}

#[test]
fn a_press_closes_each_transient_layer_it_lands_outside_of_and_nothing_else() {
    let mut layers = stack(&[
        Layer::kept("panel"),
        Layer::transient("parent"),
        Layer::transient("child").inside("parent"),
        Layer::transient("grandchild").inside("child"),
    ]);
    let cases = [
        ("parent", Landed::In("grandchild"), vec![]),
        ("parent", Landed::Trigger("child"), vec![]),
        ("parent", Landed::Trigger("parent"), vec![]),
        (
            "child",
            Landed::In("parent"),
            dismissed("child", Reason::OutsidePress),
        ),
        (
            "child",
            Landed::Trigger("parent"),
            dismissed("child", Reason::OutsidePress),
        ),
        (
            "parent",
            Landed::In("panel"),
            dismissed("parent", Reason::OutsidePress),
        ),
        (
            "parent",
            Landed::Elsewhere,
            dismissed("parent", Reason::OutsidePress),
        ),
        ("panel", Landed::Elsewhere, vec![]),
        ("gone", Landed::Elsewhere, vec![]),
    ];
    for (heard, landed, effects) in cases {
        assert_eq!(
            press(&mut layers, heard, landed.clone()),
            effects,
            "{heard} {landed:?}"
        );
    }
}

#[test]
fn a_modal_layer_keeps_the_presses_of_the_layers_under_it_but_not_of_its_own_children() {
    let mut layers = stack(&[
        Layer::transient("page"),
        Layer::kept("dialog").modal(true),
        Layer::transient("picker").inside("dialog"),
    ]);
    assert_eq!(press(&mut layers, "page", Landed::Elsewhere), []);
    assert_eq!(
        press(&mut layers, "picker", Landed::In("dialog")),
        dismissed("picker", Reason::OutsidePress)
    );
}

#[test]
fn closing_a_parent_hands_its_children_to_the_parent_above_it() {
    let mut layers = stack(&[
        Layer::transient("outer"),
        Layer::transient("middle").inside("outer"),
        Layer::transient("inner").inside("middle"),
    ]);
    layers.on(Input::Close("middle"));
    assert_eq!(press(&mut layers, "outer", Landed::In("inner")), []);
    assert_eq!(layers.top(), Some(&"inner"));
}

#[test]
fn reopening_a_layer_keeps_its_place_in_the_order() {
    let mut layers = stack(&[Layer::transient("a"), Layer::transient("b")]);
    layers.on(Input::Open(Layer::transient("a")));
    assert_eq!(layers.top(), Some(&"b"));
    assert_eq!(layers.keys().copied().collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn the_window_losing_focus_closes_transient_layers_newest_first_and_keeps_the_rest() {
    let mut layers = stack(&[
        Layer::kept("panel"),
        Layer::transient("popover"),
        Layer::kept("dialog").modal(true),
        Layer::transient("menu").inside("dialog").modal(true),
    ]);
    assert_eq!(
        layers.on(Input::Blur),
        [
            Effect::Dismiss("menu", Reason::FocusOut),
            Effect::Dismiss("popover", Reason::FocusOut),
        ]
    );
}

#[test]
fn a_parent_registered_after_its_child_still_sits_under_it() {
    let mut layers = stack(&[
        Layer::transient("picker").inside("panel"),
        Layer::transient("panel"),
    ]);
    assert_eq!(
        layers.on(escape(&[])),
        dismissed("picker", Reason::EscapeKey)
    );
}
