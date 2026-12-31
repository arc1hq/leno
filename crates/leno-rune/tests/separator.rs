use leno_rune::separator;
use rune::{Env, Runtime, col, el, rune_a11y::Orientation};

#[test]
fn separators_expose_orientation_and_hide_decorations() {
    let mut rt = Runtime::new(
        (),
        |(), _| {
            col()
                .child(separator::vertical(el().key("vertical").size(1.0, 10.0)))
                .child(separator::horizontal(
                    el().key("horizontal").size(20.0, 1.0),
                ))
                .child(separator::decorative(
                    el().key("decoration").role("separator").size(20.0, 1.0),
                ))
        },
        (240.0, 140.0),
        Env::default(),
    );
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let node = |key| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.author_id() == Some(key))
            .map(|(_, n)| n)
    };
    assert_eq!(
        node("vertical").unwrap().orientation(),
        Some(Orientation::Vertical)
    );
    assert_eq!(
        node("horizontal").unwrap().orientation(),
        Some(Orientation::Horizontal)
    );
    assert!(node("decoration").is_none());
}
