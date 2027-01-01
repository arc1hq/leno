#![cfg(test)]

use std::rc::Rc;

use gpui::{
    Context, Entity, Modifiers, MouseButton, PinchEvent, Render, ScrollDelta, ScrollEvent,
    TestAppContext, TouchPhase, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui::image_cropper::{Change, Crop, Handler, ImageCropper, Options, Reason, Zoom};

const START: Crop = Crop::new(100, 100, 200, 100);

struct Photo {
    cropper: ImageCropper,
    crop: Crop,
    options: Options,
    accept: bool,
    shown: bool,
    asked: Vec<Reason>,
    outer_keys: Vec<String>,
}

impl Photo {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            cropper: ImageCropper::new(cx),
            crop: START,
            options: Options::new([800, 600]),
            accept: true,
            shown: true,
            asked: vec![],
            outer_keys: vec![],
        }
    }

    fn apply(&mut self, change: &Change) -> bool {
        self.asked.push(change.reason);
        if self.accept {
            self.crop = change.crop;
        }
        self.accept
    }
}

fn handler(view: Entity<Photo>) -> Handler {
    Rc::new(move |change, _, cx| view.update(cx, |this, _| this.apply(change)))
}

impl Render for Photo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.cropper.layout(self.crop, self.options);
        let send = handler(cx.entity());
        let surface = div().id("photo").size_full();
        let surface = (self.shown).then(|| self.cropper.bind(surface, "Photo", &send, window));
        div()
            .size_full()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, _| {
                this.outer_keys.push(event.keystroke.key.clone());
            }))
            .children(surface)
    }
}

type Cx<'a> = &'a mut VisualTestContext;

/// The image is drawn at half its size, 12 points from the edges.
fn open(cx: &mut TestAppContext) -> (Entity<Photo>, Cx<'_>) {
    let (view, cx) = cx.add_window_view(Photo::new);
    cx.simulate_resize(size(px(424.), px(324.)));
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

fn crop(view: &Entity<Photo>, cx: Cx) -> Crop {
    read(view, cx, |v| v.crop)
}

fn press(cx: Cx, button: MouseButton, [x, y]: [f32; 2]) {
    let at = point(px(x), px(y));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, button, Modifiers::default());
    cx.run_until_parked();
}

fn slide(cx: Cx, button: MouseButton, [x, y]: [f32; 2]) {
    cx.simulate_mouse_move(point(px(x), px(y)), button, Modifiers::default());
    cx.run_until_parked();
}

fn up(cx: Cx, button: MouseButton, [x, y]: [f32; 2]) {
    cx.simulate_mouse_up(point(px(x), px(y)), button, Modifiers::default());
    cx.run_until_parked();
}

fn drag(cx: Cx, from: [f32; 2], to: [f32; 2]) {
    press(cx, MouseButton::Left, from);
    slide(cx, MouseButton::Left, to);
    up(cx, MouseButton::Left, to);
}

fn keys(cx: Cx, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn focus(cx: Cx) {
    cx.update(Window::focus_next);
    cx.run_until_parked();
}

fn is_focused(view: &Entity<Photo>, cx: Cx) -> bool {
    let cropper = read(view, cx, |v| v.cropper.clone());
    cx.update(|window, _| cropper.focus_handle().is_focused(window))
}

fn tree(cx: Cx) -> String {
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
}

#[gpui::test]
fn the_pointer_moves_resizes_and_draws(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let frame = read(&view, cx, |v| v.cropper.frame());
    assert_eq!(frame, Some([62., 62., 100., 50.]));
    drag(cx, [100., 90.], [110., 95.]);
    assert_eq!(crop(&view, cx), Crop::new(120, 110, 200, 100));
    assert!(is_focused(&view, cx));
    assert!(tree(cx).contains("Crop 200 by 100 at 120, 110."));
    // The right edge.
    drag(cx, [172., 92.], [192., 92.]);
    assert_eq!(crop(&view, cx), Crop::new(120, 110, 240, 100));
    // Outside, only where that is allowed.
    drag(cx, [212., 212.], [312., 262.]);
    assert_eq!(crop(&view, cx).width, 240);
    change(&view, cx, |v| v.options.draw = true);
    drag(cx, [212., 212.], [312., 262.]);
    assert_eq!(crop(&view, cx), Crop::new(400, 400, 200, 100));
    let asked = read(&view, cx, |v| v.asked.clone());
    assert_eq!(asked, [Reason::Move, Reason::Resize, Reason::Draw]);
}

#[gpui::test]
fn a_drag_shows_before_it_is_stored_and_escape_puts_it_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    press(cx, MouseButton::Left, [100., 90.]);
    slide(cx, MouseButton::Left, [150., 90.]);
    assert!(read(&view, cx, |v| v.cropper.is_dragging()));
    assert_eq!(read(&view, cx, |v| v.cropper.crop().x), 200);
    assert_eq!(crop(&view, cx), START);
    keys(cx, "escape");
    assert_eq!(read(&view, cx, |v| v.cropper.crop()), START);
    assert!(tree(cx).contains("Cancelled."));
    slide(cx, MouseButton::Left, [160., 90.]);
    up(cx, MouseButton::Left, [160., 90.]);
    assert_eq!(crop(&view, cx), START);
    assert!(read(&view, cx, |v| v.asked.is_empty()));
    // Without a drag, Escape is for what is around the cropper.
    keys(cx, "escape");
    assert_eq!(read(&view, cx, |v| v.outer_keys.clone()), ["escape"]);
}

#[gpui::test]
fn the_wheel_and_a_pinch_zoom_and_then_the_image_moves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_event(PinchEvent {
        position: point(px(112.), px(87.)),
        delta: 1.,
        modifiers: Modifiers::default(),
        phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    assert_eq!(read(&view, cx, |v| v.cropper.zoom()), 2.);
    assert_eq!(crop(&view, cx), Crop::new(150, 125, 100, 50));
    let frame = read(&view, cx, |v| v.cropper.frame()).unwrap_or_default();
    assert!((frame[2] - 100.).abs() < 0.1 && (frame[3] - 50.).abs() < 0.1);
    // Space, or the middle button, takes the image from anywhere.
    press(cx, MouseButton::Middle, [112., 87.]);
    slide(cx, MouseButton::Middle, [92., 87.]);
    up(cx, MouseButton::Middle, [92., 87.]);
    assert_eq!(crop(&view, cx), Crop::new(170, 125, 100, 50));
    keys(cx, "space");
    drag(cx, [112., 87.], [132., 87.]);
    assert_eq!(crop(&view, cx), Crop::new(150, 125, 100, 50));
    // One turn of the wheel zooms only so far.
    for _ in 0..3 {
        cx.simulate_event(ScrollEvent {
            position: point(px(112.), px(87.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-4000.))),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    assert_eq!(read(&view, cx, |v| v.cropper.zoom()), 1.);
    let asked = read(&view, cx, |v| v.asked.clone());
    assert_eq!(asked.last(), Some(&Reason::Zoom));
}

#[gpui::test]
fn keys_move_resize_zoom_and_reset(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(cx);
    assert!(is_focused(&view, cx));
    keys(cx, "right shift-down");
    assert_eq!(crop(&view, cx), Crop::new(102, 120, 200, 100));
    keys(cx, "alt-right alt-shift-down");
    assert_eq!(crop(&view, cx), Crop::new(102, 120, 202, 120));
    keys(cx, "+");
    assert_eq!(read(&view, cx, |v| v.cropper.zoom()), 1.25);
    assert!(tree(cx).contains("Zoom 125%. Crop "));
    keys(cx, "0");
    assert_eq!(read(&view, cx, |v| v.cropper.zoom()), 1.);
    assert_eq!(crop(&view, cx), Crop::new(102, 120, 202, 120));
    keys(cx, "home");
    assert_eq!(crop(&view, cx), Crop::new(0, 0, 800, 600));
    assert!(tree(cx).contains("Reset. Crop 800 by 600 at 0, 0."));
    // Keys that mean nothing here go on to the app.
    keys(cx, "x cmd-left");
    assert_eq!(read(&view, cx, |v| v.outer_keys.clone()), ["x", "left"]);
}

#[gpui::test]
fn a_refused_crop_goes_back_and_is_not_announced(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    change(&view, cx, |v| v.accept = false);
    drag(cx, [100., 90.], [150., 90.]);
    keys(cx, "right");
    let asked = read(&view, cx, |v| v.asked.clone());
    assert_eq!(asked, [Reason::Move; 2]);
    let frame = read(&view, cx, |v| v.cropper.frame());
    assert_eq!(frame, Some([62., 62., 100., 50.]));
    assert!(!tree(cx).contains("Crop 200"));
}

#[gpui::test]
fn disabling_or_removing_the_cropper_ends_a_drag(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    press(cx, MouseButton::Left, [100., 90.]);
    slide(cx, MouseButton::Left, [150., 90.]);
    change(&view, cx, |v| v.options.disabled = true);
    assert_eq!(read(&view, cx, |v| v.cropper.crop()), START);
    slide(cx, MouseButton::Left, [160., 90.]);
    up(cx, MouseButton::Left, [160., 90.]);
    keys(cx, "right");
    drag(cx, [100., 90.], [150., 90.]);
    assert_eq!(crop(&view, cx), START);
    assert!(tree(cx).contains("Disabled"));
    change(&view, cx, |v| v.options.disabled = false);
    press(cx, MouseButton::Left, [100., 90.]);
    slide(cx, MouseButton::Left, [150., 90.]);
    change(&view, cx, |v| v.shown = false);
    up(cx, MouseButton::Left, [150., 90.]);
    change(&view, cx, |v| v.shown = true);
    assert!(read(&view, cx, |v| v.asked.is_empty()));
    // The next press works.
    drag(cx, [100., 90.], [110., 90.]);
    assert_eq!(crop(&view, cx), Crop::new(120, 100, 200, 100));
}

#[gpui::test]
fn the_surface_has_a_role_a_name_and_a_value(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    let tree = tree(cx);
    for part in [
        "Group",
        "Photo",
        "200 by 100 at 100, 100",
        "Arrow keys move",
    ] {
        assert!(tree.contains(part), "{part} in {tree}");
    }
}

#[gpui::test]
fn the_app_zooms_and_resets(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let cropper = read(&view, cx, |v| v.cropper.clone());
    let send = handler(view.clone());
    cx.update(|window, cx| cropper.zoom_to(Zoom::To(2.), &send, window, cx));
    cx.run_until_parked();
    assert_eq!(crop(&view, cx), Crop::new(150, 125, 100, 50));
    assert!(!tree(cx).contains("Zoom 200%"));
    cx.update(|window, cx| cropper.reset(&send, window, cx));
    cx.run_until_parked();
    assert_eq!(cropper.zoom(), 1.);
    assert_eq!(crop(&view, cx), Crop::new(0, 0, 800, 600));
}
