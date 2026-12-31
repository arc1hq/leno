use rune::{Color, Key, KeyEvent, Mods, PhysicalInput, PhysicalKeyCode, Runtime, rune_a11y::Node};

pub fn rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

pub fn center<S: 'static>(rt: &Runtime<S>, key: &str) -> (f32, f32) {
    let [x, y, w, h] = rect(rt, key);
    (x + w / 2.0, y + h / 2.0)
}

pub fn point<S: 'static>(rt: &mut Runtime<S>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

pub fn click<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let at = center(rt, key);
    click_at(rt, at);
}

pub fn click_at<S: 'static>(rt: &mut Runtime<S>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

pub fn press<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

pub fn chord<S: 'static>(rt: &mut Runtime<S>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

pub fn space() -> Key {
    Key::Text(" ".into())
}

pub fn focused<S: 'static>(rt: &Runtime<S>) -> &str {
    rt.presented_focus_key().unwrap_or_default()
}

pub fn fill<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<Color> {
    let elements = rt.elements();
    let found = elements.iter().find(|e| e.key.as_deref() == Some(key));
    found.and_then(|e| e.effective_fill)
}

pub fn node<S: 'static>(rt: &Runtime<S>, key: &str) -> Node {
    let tree = rt.accessibility_tree();
    let found = tree
        .nodes
        .into_iter()
        .find(|(_, node)| node.author_id() == Some(key));
    assert!(found.is_some(), "{key} has no node");
    found.map_or_else(Default::default, |(_, node)| node)
}

pub fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

/// Repeat a key that is already down.
pub fn held<S: 'static>(rt: &mut Runtime<S>, code: PhysicalKeyCode, key: Key) {
    rt.physical_key_input(
        PhysicalInput::Key {
            key: code,
            mods: Mods::default(),
            pressed: true,
            repeat: true,
            text: None,
            consumed_mods: Mods::default(),
        },
        key.into(),
        None,
    );
    rt.frame(0.0);
}
