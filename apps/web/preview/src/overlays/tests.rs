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
fn the_middle_of_the_stage_opens_each_overlay() {
    for slug in ["hover-card", "drawer"] {
        let mut rt = runtime_at_width(slug, 264.0);
        rt.pointer_move(132.0, 144.0);
        if slug == "drawer" {
            rt.pointer_down(132.0, 144.0);
            rt.pointer_up(132.0, 144.0);
        }
        settle(&mut rt);
        let open = match slug {
            "drawer" => rt.state.overlays.filters.is_open(),
            _ => rt.state.overlays.card.is_open(),
        };
        assert!(open, "{slug}");
        assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    }
}

#[test]
fn the_drawer_keeps_the_chosen_types() {
    let mut rt = runtime_at_width("drawer", 264.0);
    click(&mut rt, "drawer-trigger");
    inside(&rt, "drawer");
    click(&mut rt, "Images");
    assert!(rt.state.choices.file_types.is_checked(&"Images"));
    click(&mut rt, "drawer-close");
    assert!(!rt.state.overlays.filters.is_open());
    assert_eq!(rt.presented_focus_key(), Some("drawer-trigger"));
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
