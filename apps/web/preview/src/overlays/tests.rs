use crate::{State, runtime, runtime_at_width};
use rune::{Key, Runtime};

fn click(rt: &mut Runtime<State>, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..12 {
        rt.frame(0.1);
    }
}

fn inside(rt: &Runtime<State>, key: &str) {
    let [x, y, w, h] = rt.presented(key).unwrap().0;
    let fits = x >= -0.5 && y >= -0.5 && x + w <= 264.5 && y + h <= 288.5;
    assert!(fits, "{key}: {x} {y} {w} {h}");
}

#[test]
fn the_middle_of_the_stage_opens_the_card() {
    let mut rt = runtime_at_width("hover-card", 264.0);
    rt.pointer_move(132.0, 144.0);
    settle(&mut rt);
    assert!(rt.state.overlays.card.is_open());
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

fn map(width: f32) -> Runtime<State> {
    let mut rt = runtime_at_width("drawer", width);
    rt.set_viewport((width, 408.0), 1.0);
    settle(&mut rt);
    rt
}

#[test]
fn the_filters_hide_places_on_the_map() {
    let mut rt = map(264.0);
    assert!(rt.find("Elm Park").is_some());
    click(&mut rt, "drawer-trigger");
    assert!(rt.presented("drawer").is_some());
    click(&mut rt, "Parks");
    click(&mut rt, "drawer-close");
    assert!(!rt.state.overlays.filters.is_open());
    assert_eq!(rt.presented_focus_key(), Some("drawer-trigger"));
    assert!(rt.find("Elm Park").is_none());
}

#[test]
fn the_map_stays_usable_behind_the_smallest_drawer() {
    for width in [264.0, 640.0] {
        let mut rt = map(width);
        click(&mut rt, "places-trigger");
        assert!(rt.state.overlays.places.is_page_usable());
        click(&mut rt, "Tide Museum");
        assert_eq!(rt.state.overlays.place, "Tide Museum");
        assert!(rt.state.overlays.places.is_open());
        rt.update(|s, tx| tx.focus(s.overlays.places.handle_id(), true));
        settle(&mut rt);
        rt.key(Key::Up.into());
        settle(&mut rt);
        assert!(!rt.state.overlays.places.is_page_usable());
        rt.key(Key::Escape.into());
        settle(&mut rt);
        assert!(!rt.state.overlays.places.is_open());
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    }
}

#[test]
fn the_area_says_what_ran() {
    let mut rt = runtime_at_width("context-menu", 264.0);
    rt.pointer_move(20.0, 100.0);
    rt.secondary_down(20.0, 100.0);
    rt.secondary_up(20.0, 100.0);
    settle(&mut rt);
    inside(&rt, "clip:panel:0");
    click(&mut rt, "clip:item:0:1");
    assert_eq!(rt.state.overlays.ran, "Copy");
    assert!(rt.presented("ran").is_some());
}

#[test]
fn view_checks_stay_and_menus_fit() {
    let mut rt = runtime_at_width("menubar", 264.0);
    click(&mut rt, "menus:2");
    inside(&rt, "menus:2:panel:0");
    click(&mut rt, "menus:2:item:0:1");
    assert_eq!(rt.state.overlays.shown, [true, true]);
    rt.key(Key::Escape.into());
    settle(&mut rt);
    click(&mut rt, "menus:0");
    inside(&rt, "menus:0:panel:0");
}

#[test]
fn disabling_the_page_closes_what_is_open() {
    let mut rt = runtime("menubar");
    click(&mut rt, "menus:0");
    let demo = |slug| *crate::DEMOS.iter().find(|(id, _)| *id == slug).unwrap();
    rt.update(move |s, tx| s.configure(demo("menubar"), false, false, true, 0, tx));
    settle(&mut rt);
    assert_eq!(rt.state.overlays.menus.open(), None);

    let mut rt = runtime("drawer");
    click(&mut rt, "drawer-trigger");
    rt.update(move |s, tx| s.configure(demo("drawer"), false, false, true, 0, tx));
    settle(&mut rt);
    assert!(!rt.state.overlays.filters.is_open());
}
