#![cfg(test)]

use std::{sync::Arc, time::Duration};

use gpui::{
    Bounds, Context, Entity, Image, ImageFormat, ImageSource, LOADING_DELAY, Modifiers,
    MouseButton, Pixels, Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*,
    px, size,
};
use leno_gpui_ui::{
    ImageCropper,
    image_cropper::{Crop, Model, Options},
    theme,
};

const START: Crop = Crop::new(100, 100, 200, 100);

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Photo {
    model: Model,
    image: ImageSource,
    options: Options,
    crop: Crop,
    round: bool,
    controls: bool,
    rtl: bool,
    dark: bool,
    accept: bool,
}

impl Photo {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="600"/>"#;
        let image = Image::from_bytes(ImageFormat::Svg, svg.to_vec());
        Self {
            model: Model::new("photo", cx),
            image: Arc::new(image).into(),
            options: Options::new([800, 600]),
            crop: START,
            round: false,
            controls: true,
            rtl: false,
            dark: false,
            accept: true,
        }
    }
}

impl Render for Photo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let (style, image) = (theme(self.dark), self.image.clone());
        let cropper = ImageCropper::new(style, "photo", "Photo", image, self.options)
            .round(self.round)
            .controls(self.controls)
            .rtl(self.rtl)
            .on_change(move |change, _, cx| {
                view.update(cx, |this, _| {
                    if this.accept {
                        this.crop = change.crop;
                    }
                    this.accept
                })
            })
            .build(&self.model, self.crop, window, cx);
        div().size_full().child(cropper)
    }
}

type Cx<'a> = &'a mut VisualTestContext;

fn open(cx: &mut TestAppContext) -> (Entity<Photo>, Cx<'_>) {
    let (view, cx) = cx.add_window_view(Photo::new);
    cx.simulate_resize(size(px(424.), px(360.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn read<R>(view: &Entity<Photo>, cx: Cx, read: impl FnOnce(&Photo) -> R) -> R {
    view.read_with(cx, |photo, _| read(photo))
}

fn change(view: &Entity<Photo>, cx: Cx, change: impl FnOnce(&mut Photo)) {
    view.update(cx, |photo, cx| {
        change(photo);
        cx.notify();
    });
    cx.run_until_parked();
}

fn bounds(cx: Cx, part: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(part)
}

fn down(cx: Cx, at: gpui::Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn slide(cx: Cx, at: gpui::Point<Pixels>) {
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn up(cx: Cx, at: gpui::Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn click(cx: Cx, part: &'static str) {
    let at = bounds(cx, part).unwrap().center();
    down(cx, at);
    up(cx, at);
}

fn keys(cx: Cx, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn next(cx: Cx) {
    cx.update(Window::focus_next);
    cx.run_until_parked();
}

fn tree(cx: Cx) -> String {
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
}

#[gpui::test]
fn people_drag_what_they_see_and_get_lines_meanwhile(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let frame = bounds(cx, "photo-frame").unwrap();
    assert!(bounds(cx, "photo-thirds").is_none());
    down(cx, frame.center());
    let to = frame.center() + point(px(20.), px(10.));
    slide(cx, to);
    assert!(bounds(cx, "photo-thirds").is_some());
    let moved = bounds(cx, "photo-frame").unwrap();
    assert!((moved.origin.x - frame.origin.x - px(20.)).abs() < px(1.));
    assert_eq!(read(&view, cx, |v| v.crop), START);
    assert_ne!(read(&view, cx, |v| v.model.crop()), START);
    up(cx, to);
    assert!(bounds(cx, "photo-thirds").is_none());
    let crop = read(&view, cx, |v| v.crop);
    assert!(crop.x > 100 && crop.y > 100 && crop.width == 200);
    // The corner that people see is the one that they drag.
    let frame = bounds(cx, "photo-frame").unwrap();
    down(cx, frame.bottom_right());
    slide(cx, frame.bottom_right() + point(px(20.), px(20.)));
    up(cx, frame.bottom_right() + point(px(20.), px(20.)));
    let wider = read(&view, cx, |v| v.crop);
    assert_eq!((wider.x, wider.y), (crop.x, crop.y));
    assert!(wider.width > 200 && wider.height > 100);
}

#[gpui::test]
fn the_controls_zoom_and_reset(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let frame = bounds(cx, "photo-frame").unwrap();
    click(cx, "photo-in");
    assert_eq!(read(&view, cx, |v| v.model.zoom()), 1.25);
    assert_eq!(read(&view, cx, |v| v.crop.width), 160);
    let now = bounds(cx, "photo-frame").unwrap();
    assert!((now.size.width - frame.size.width).abs() < px(1.));
    click(cx, "photo-out");
    assert_eq!(read(&view, cx, |v| v.crop), START);
    // The slider says and sets the same zoom.
    let track = bounds(cx, "photo-zoom").unwrap();
    down(cx, track.center());
    up(cx, track.center());
    let zoom = read(&view, cx, |v| v.model.zoom());
    assert!((3.0..3.4).contains(&zoom), "{zoom}");
    let percent = format!("{}%", (zoom * 100.).round());
    assert!(tree(cx).contains(&percent));
    keys(cx, "right");
    assert!(read(&view, cx, |v| v.model.zoom()) > zoom);
    click(cx, "photo-reset");
    assert_eq!(read(&view, cx, |v| v.model.zoom()), 1.);
    assert_eq!(read(&view, cx, |v| v.crop), Crop::new(0, 0, 800, 600));
    change(&view, cx, |v| v.controls = false);
    assert!(bounds(cx, "photo-in").is_none());
}

#[gpui::test]
fn keys_work_on_the_image_and_show_where_they_go(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert!(bounds(cx, "photo-focus").is_none());
    next(cx);
    keys(cx, "shift-right");
    assert!(read(&view, cx, |v| v.crop.x) > 100);
    assert_eq!(bounds(cx, "photo-focus"), bounds(cx, "photo-surface"));
    let frame = bounds(cx, "photo-frame").unwrap();
    down(cx, frame.center());
    up(cx, frame.center());
    assert!(bounds(cx, "photo-focus").is_none());
    let tree = tree(cx);
    for part in ["Photo", "Zoom in", "Zoom out", "Reset", "\"Zoom\""] {
        assert!(tree.contains(part), "{part}");
    }
}

#[gpui::test]
fn a_refused_crop_goes_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    change(&view, cx, |v| v.accept = false);
    let frame = bounds(cx, "photo-frame").unwrap();
    down(cx, frame.center());
    slide(cx, frame.center() + point(px(40.), px(0.)));
    up(cx, frame.center() + point(px(40.), px(0.)));
    assert_eq!(bounds(cx, "photo-frame").unwrap(), frame);
    assert_eq!(read(&view, cx, |v| v.crop), START);
}

#[gpui::test]
fn a_disabled_cropper_only_shows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    change(&view, cx, |v| v.options.disabled = true);
    let frame = bounds(cx, "photo-frame").unwrap();
    down(cx, frame.center());
    slide(cx, frame.center() + point(px(40.), px(0.)));
    up(cx, frame.center() + point(px(40.), px(0.)));
    for part in ["photo-in", "photo-reset", "photo-zoom"] {
        click(cx, part);
    }
    assert_eq!(read(&view, cx, |v| v.crop), START);
    assert_eq!(read(&view, cx, |v| v.model.zoom()), 1.);
}

#[gpui::test]
fn controls_mirror_and_a_round_dark_cropper_draws(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let left = |cx: Cx, part| bounds(cx, part).unwrap().origin.x;
    assert!(left(cx, "photo-out") < left(cx, "photo-in"));
    let frame = bounds(cx, "photo-frame").unwrap();
    change(&view, cx, |v| {
        (v.rtl, v.round, v.dark) = (true, true, true);
    });
    assert!(left(cx, "photo-out") > left(cx, "photo-in"));
    assert!(left(cx, "photo-in") > left(cx, "photo-reset"));
    assert_eq!(bounds(cx, "photo-frame").unwrap(), frame);
}

#[gpui::test]
fn without_a_picture_it_says_why_and_takes_no_crop(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let svg = read(&view, cx, |v| v.image.clone());
    let broken = Arc::new(Image::from_bytes(ImageFormat::Png, vec![0; 8]));
    change(&view, cx, |v| v.image = broken.into());
    assert!(bounds(cx, "photo-frame").is_none());
    assert!(tree(cx).contains("This image can’t be shown"));
    for part in ["photo-in", "photo-reset", "photo-surface"] {
        click(cx, part);
    }
    next(cx);
    keys(cx, "right");
    assert_eq!(read(&view, cx, |v| v.crop), START);
    change(&view, cx, |v| v.image = svg);
    assert!(bounds(cx, "photo-frame").is_some());
    click(cx, "photo-in");
    assert_ne!(read(&view, cx, |v| v.crop), START);
}

#[gpui::test]
fn a_slow_picture_shows_that_it_loads(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let slow = ImageSource::Custom(Arc::new(|_, _| None));
    change(&view, cx, |v| v.image = slow);
    assert!(bounds(cx, "photo-frame").is_none());
    // GPUI measures this delay with the real clock.
    std::thread::sleep(LOADING_DELAY + Duration::from_millis(20));
    change(&view, cx, |_| {});
    assert!(tree(cx).contains("Loading the image"));
}
