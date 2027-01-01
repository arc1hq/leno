use super::Diagram;
use crate::{State, runtime};
use rune::{Key, Runtime};

fn keys(rt: &mut Runtime<State>, keys: &[Key]) {
    for key in keys {
        rt.key(key.clone().into());
        rt.frame(0.1);
    }
}

fn open() -> Runtime<State> {
    let mut rt = runtime("canvas");
    rt.frame(0.1);
    rt.update(|_, tx| tx.focus("poster", true));
    rt.frame(0.1);
    rt
}

fn center(rt: &Runtime<State>, key: &str) -> (f32, f32) {
    let [x, y, w, h] = rt.presented(key).unwrap().0;
    (x + w / 2.0, y + h / 2.0)
}

fn drag(rt: &mut Runtime<State>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    rt.frame(0.1);
    rt.pointer_move(to.0, to.1);
    rt.frame(0.1);
    rt.pointer_up(to.0, to.1);
    rt.frame(0.1);
}

#[test]
fn everything_starts_in_view_above_the_zoom_buttons() {
    let rt = open();
    let [_, top, ..] = rt.presented("poster-controls").unwrap().0;
    for item in &rt.state.diagram.data.items {
        let [x, y, w, h] = rt
            .presented(&format!("poster-item-{}", item.key))
            .unwrap()
            .0;
        assert!(
            x >= 0.0 && y >= 0.0 && x + w <= 640.0 && y + h <= top,
            "{}",
            item.key
        );
    }
}

#[test]
fn linking_the_caption_completes_the_poster() {
    let mut rt = open();
    let note = |rt: &Runtime<State>| {
        let Diagram { data, caption, .. } = &rt.state.diagram;
        data.note("poster", &caption.text).to_owned()
    };
    assert_eq!(note(&rt), "Needs a caption");
    let (from, to) = (
        center(&rt, "poster-caption-out"),
        center(&rt, "poster-poster-text"),
    );
    drag(&mut rt, from, to);
    assert_eq!(note(&rt), "Autumn sale");
    drag(&mut rt, from, to);
    assert_eq!(note(&rt), "Needs a caption");
}

#[test]
fn deleting_an_item_takes_its_links_along() {
    let mut rt = open();
    let at = center(&rt, "poster-item-blur");
    drag(&mut rt, at, at);
    assert_eq!(rt.state.diagram.canvas.view().selection(), ["blur"]);
    keys(&mut rt, &[Key::Delete]);
    assert_eq!(rt.state.diagram.data.items.len(), 3);
    assert_eq!(rt.state.diagram.data.links.len(), 0);
}

#[test]
fn the_caption_takes_text_without_moving_its_item() {
    let mut rt = open();
    let before = rt.state.diagram.data.items.clone();
    let at = center(&rt, "caption-text");
    drag(&mut rt, at, at);
    rt.key(Key::End.into());
    rt.key(Key::Text("!".into()).into());
    rt.frame(0.1);
    assert_eq!(rt.state.diagram.caption.text, "Autumn sale!");
    keys(&mut rt, &[Key::Backspace]);
    assert_eq!(rt.state.diagram.data.items, before);
}
