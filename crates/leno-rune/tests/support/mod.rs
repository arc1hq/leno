use rune::{
    Key, KeyEvent, LiveRegion, Mods, PhysicalInput, PointerButton, Runtime, rune_a11y::Node,
};

pub fn rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

pub fn press<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    chord(rt, key, Mods::NONE);
}

pub fn chord<S: 'static>(rt: &mut Runtime<S>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

pub fn text<S: 'static>(rt: &mut Runtime<S>, text: &str) {
    press(rt, Key::Text(text.into()));
}

pub fn tab<S: 'static>(rt: &mut Runtime<S>) {
    press(rt, Key::Tab);
}

/// Hold these modifiers for what the pointer does next.
pub fn hold<S: 'static>(rt: &mut Runtime<S>, mods: Mods) {
    rt.physical_input(PhysicalInput::Modifiers(mods));
    rt.frame(0.0);
}

pub fn down<S: 'static>(rt: &mut Runtime<S>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
    rt.pointer_down(x, y);
    rt.frame(0.0);
}

pub fn slide<S: 'static>(rt: &mut Runtime<S>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

pub fn up<S: 'static>(rt: &mut Runtime<S>, x: f32, y: f32) {
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

pub fn drag<S: 'static>(rt: &mut Runtime<S>, from: [f32; 2], to: [f32; 2]) {
    down(rt, from[0], from[1]);
    slide(rt, to[0], to[1]);
    up(rt, to[0], to[1]);
}

pub fn middle<S: 'static>(rt: &mut Runtime<S>, from: [f32; 2], to: [f32; 2]) {
    rt.pointer_move(from[0], from[1]);
    rt.button_down(from[0], from[1], PointerButton::Middle);
    rt.frame(0.0);
    slide(rt, to[0], to[1]);
    rt.button_up(to[0], to[1], PointerButton::Middle);
    rt.frame(0.0);
}

pub fn focused<S: 'static>(rt: &Runtime<S>) -> &str {
    rt.presented_focus_key().unwrap_or_default()
}

/// What was announced since the last call.
pub fn said<S: 'static>(rt: &mut Runtime<S>) -> Vec<String> {
    let said = rt.take_announcements();
    assert!(said.iter().all(|(_, how)| *how == LiveRegion::Polite));
    said.into_iter().map(|(words, _)| words).collect()
}

pub fn node<S: 'static>(rt: &Runtime<S>, key: &str) -> Node {
    let tree = rt.accessibility_tree();
    let mut nodes = tree.nodes.into_iter();
    let found = nodes.find(|(_, node)| node.author_id() == Some(key));
    assert!(found.is_some(), "{key} has no node");
    found.map_or_else(Default::default, |(_, node)| node)
}
