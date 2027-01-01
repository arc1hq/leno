use super::configure;
use crate::Gallery;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use leno_gpui_ui::drawer::SnapPoint;

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(gpui::Window::simulate_next_frame);
    cx.run_until_parked();
}

#[gpui::test]
fn the_map_stays_usable_behind_the_smallest_drawer(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("drawer", window, cx));
    cx.update(|window, _| window.activate_window());
    for width in [264., 640.] {
        cx.simulate_resize(size(px(width), px(408.)));
        configure(&view, cx, "drawer", false);
        let places = view.read_with(cx, |s, _| s.map.places.clone());
        cx.update(|window, cx| places.open(window, cx));
        settle(cx);
        assert!(places.is_page_usable());
        let museum = cx.debug_bounds("Tide Museum").unwrap().center();
        cx.simulate_click(museum, Modifiers::default());
        settle(cx);
        assert_eq!(
            view.read_with(cx, |s, _| s.map.place.clone()),
            "Tide Museum"
        );
        assert!(places.is_open());
        cx.update(|window, cx| places.snap_to(SnapPoint::Fraction(1.), window, cx));
        settle(cx);
        assert!(!places.is_page_usable());
        cx.update(|window, cx| places.close(window, cx));
        settle(cx);
        assert!(!places.is_open());
    }
}

#[gpui::test]
fn the_filters_hide_places_on_the_map(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("drawer", window, cx));
    cx.simulate_resize(size(px(640.), px(408.)));
    configure(&view, cx, "drawer", false);
    assert!(cx.debug_bounds("Elm Park").is_some());
    view.update(cx, |s, cx| {
        s.map.kinds.press(&"Parks");
        cx.notify();
    });
    settle(cx);
    assert!(cx.debug_bounds("Elm Park").is_none());
}
