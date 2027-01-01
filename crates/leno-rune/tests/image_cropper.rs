#![cfg(test)]

mod support;

use leno_rune::image_cropper::{self, Area, Crop, Model, Options, Reason, Zoom};
use rune::{
    Cursor, Cx, El, Env, Key, KeyEvent, MagnifyEvent, Mods, Runtime, Tx, WheelEvent, col, el,
    rune_a11y::Role,
};
use support::{
    chord, down, drag, focused, hold, middle, node, press, rect, said, slide, tab, text, up,
};

const START: Crop = Crop::new(100, 100, 200, 100);

struct Photo {
    cropper: Model,
    crop: Crop,
    options: Options,
    accept: bool,
    shown: bool,
    asked: Vec<Reason>,
    outer_keys: Vec<Key>,
}

impl Photo {
    fn on(&mut self, event: image_cropper::Event, tx: &mut Tx) {
        let Some(asked) = self.cropper.on(event, self.crop, tx) else {
            return;
        };
        self.asked.push(asked.change().reason);
        if self.accept {
            self.crop = asked.accept(tx).crop;
        }
    }

    fn area(&self) -> Area {
        Area::new("photo", "Photo", self.options)
    }
}

fn view(s: &Photo, _: &mut Cx<Photo>) -> El {
    let surface = (s.shown).then(|| {
        let element = el().size(424.0, 324.0);
        (s.area()).surface(element, s.crop, &s.cropper, Photo::on)
    });
    col()
        .key("outer")
        .on_key(|s: &mut Photo, event: &KeyEvent, _: &mut Tx| {
            s.outer_keys.push(event.key.clone());
            false
        })
        .children(surface)
}

/// The image is drawn at half its size, 12 points from the edges.
fn open() -> Runtime<Photo> {
    let photo = Photo {
        cropper: Model::new(),
        crop: START,
        options: Options::new([800, 600]),
        accept: true,
        shown: true,
        asked: vec![],
        outer_keys: vec![],
    };
    let mut rt = Runtime::new(photo, view, (424.0, 324.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn change(rt: &mut Runtime<Photo>, change: impl FnOnce(&mut Photo)) {
    rt.update(|s, _| change(s));
    rt.frame(0.0);
}

fn shown(rt: &Runtime<Photo>) -> Crop {
    let s = &rt.state;
    s.area().shown(&s.cropper).crop(s.crop)
}

fn zoom(rt: &Runtime<Photo>) -> f32 {
    let s = &rt.state;
    s.area().shown(&s.cropper).zoom(s.crop)
}

fn frame(rt: &Runtime<Photo>) -> [f32; 4] {
    let s = &rt.state;
    let frame = s.area().shown(&s.cropper).frame(s.crop);
    frame.unwrap_or_default()
}

#[test]
fn the_pointer_moves_resizes_and_draws() {
    let mut rt = open();
    assert_eq!(rect(&rt, "photo")[2..], [424.0, 324.0]);
    assert_eq!(frame(&rt), [62.0, 62.0, 100.0, 50.0]);
    drag(&mut rt, [100.0, 90.0], [110.0, 95.0]);
    assert_eq!(rt.state.crop, Crop::new(120, 110, 200, 100));
    assert_eq!(focused(&rt), "photo");
    assert_eq!(said(&mut rt), ["Crop 200 by 100 at 120, 110."]);
    // The right edge.
    slide(&mut rt, 172.0, 92.0);
    assert_eq!(rt.cursor(), Cursor::ResizeEw);
    drag(&mut rt, [172.0, 92.0], [192.0, 92.0]);
    assert_eq!(rt.state.crop, Crop::new(120, 110, 240, 100));
    // Outside, only where that is allowed.
    drag(&mut rt, [212.0, 212.0], [312.0, 262.0]);
    assert_eq!(rt.state.crop.width, 240);
    change(&mut rt, |s| s.options.draw = true);
    drag(&mut rt, [212.0, 212.0], [312.0, 262.0]);
    assert_eq!(rt.state.crop, Crop::new(400, 400, 200, 100));
    let asked = [Reason::Move, Reason::Resize, Reason::Draw];
    assert_eq!(rt.state.asked, asked);
}

#[test]
fn a_drag_shows_before_it_is_stored_and_escape_puts_it_back() {
    let mut rt = open();
    down(&mut rt, 100.0, 90.0);
    slide(&mut rt, 150.0, 90.0);
    assert_eq!(shown(&rt).x, 200);
    assert_eq!(rt.state.crop, START);
    press(&mut rt, Key::Escape);
    assert_eq!(shown(&rt), START);
    assert_eq!(said(&mut rt), ["Cancelled."]);
    slide(&mut rt, 160.0, 90.0);
    up(&mut rt, 160.0, 90.0);
    assert_eq!(rt.state.crop, START);
    assert_eq!(rt.state.asked, [] as [Reason; 0]);
    // Without a drag, Escape is for what is around the cropper.
    rt.state.outer_keys.clear();
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.outer_keys, [Key::Escape]);
}

#[test]
fn the_wheel_and_a_pinch_zoom_and_then_the_image_moves() {
    let mut rt = open();
    rt.pointer_move(112.0, 87.0);
    rt.magnify_event(MagnifyEvent::new(1.0).at(112.0, 87.0));
    rt.frame(0.0);
    assert!((zoom(&rt) - 2.0).abs() < 0.001);
    assert_eq!(rt.state.crop, Crop::new(150, 125, 100, 50));
    let [_, _, w, h] = frame(&rt);
    assert!((w - 100.0).abs() < 0.1 && (h - 50.0).abs() < 0.1);
    // Space, or the middle button, takes the image from anywhere.
    middle(&mut rt, [112.0, 87.0], [92.0, 87.0]);
    assert_eq!(rt.state.crop, Crop::new(170, 125, 100, 50));
    text(&mut rt, " ");
    drag(&mut rt, [112.0, 87.0], [132.0, 87.0]);
    rt.key_up(Key::Text(" ".into()).into());
    rt.frame(0.0);
    assert_eq!(rt.state.crop, Crop::new(150, 125, 100, 50));
    // One turn of the wheel zooms only so far.
    for _ in 0..3 {
        rt.wheel_event(WheelEvent::new(0.0, -4000.0).at(112.0, 87.0).precise(true));
        rt.frame(0.0);
    }
    assert!((zoom(&rt) - 1.0).abs() < 0.001, "{}", zoom(&rt));
    assert_eq!(rt.state.asked.last(), Some(&Reason::Zoom));
}

#[test]
fn keys_move_resize_zoom_and_reset() {
    let mut rt = open();
    tab(&mut rt);
    assert_eq!(focused(&rt), "photo");
    press(&mut rt, Key::Right);
    chord(&mut rt, Key::Down, Mods::SHIFT);
    assert_eq!(rt.state.crop, Crop::new(102, 120, 200, 100));
    chord(&mut rt, Key::Right, Mods::ALT);
    chord(&mut rt, Key::Down, Mods::ALT | Mods::SHIFT);
    assert_eq!(rt.state.crop, Crop::new(102, 120, 202, 120));
    said(&mut rt);
    text(&mut rt, "+");
    assert!((zoom(&rt) - 1.25).abs() < 0.001);
    assert!(said(&mut rt).iter().all(|it| it.starts_with("Zoom 125%.")));
    text(&mut rt, "0");
    assert_eq!(rt.state.crop, Crop::new(102, 120, 202, 120));
    said(&mut rt);
    press(&mut rt, Key::Home);
    assert_eq!(rt.state.crop, Crop::new(0, 0, 800, 600));
    assert_eq!(said(&mut rt), ["Reset. Crop 800 by 600 at 0, 0."]);
    // Keys that mean nothing here go on to the app.
    rt.state.outer_keys.clear();
    text(&mut rt, "x");
    assert_eq!(rt.state.outer_keys, [Key::Text("x".into())]);
}

#[test]
fn shift_keeps_the_shape_while_the_pointer_resizes() {
    let mut rt = open();
    down(&mut rt, 162.0, 112.0);
    hold(&mut rt, Mods::SHIFT);
    slide(&mut rt, 202.0, 112.0);
    up(&mut rt, 202.0, 112.0);
    let Crop { width, height, .. } = rt.state.crop;
    assert!(width > 200 && width == height * 2, "{width} {height}");
}

#[test]
fn a_refused_crop_goes_back_and_is_not_announced() {
    let mut rt = open();
    rt.state.accept = false;
    drag(&mut rt, [100.0, 90.0], [150.0, 90.0]);
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.asked, [Reason::Move; 2]);
    assert_eq!(frame(&rt), [62.0, 62.0, 100.0, 50.0]);
    assert_eq!(said(&mut rt), [] as [&str; 0]);
}

#[test]
fn disabling_or_removing_the_cropper_ends_a_drag() {
    let mut rt = open();
    down(&mut rt, 100.0, 90.0);
    slide(&mut rt, 150.0, 90.0);
    change(&mut rt, |s| s.options.disabled = true);
    assert_eq!(shown(&rt), START);
    slide(&mut rt, 160.0, 90.0);
    up(&mut rt, 160.0, 90.0);
    press(&mut rt, Key::Right);
    drag(&mut rt, [100.0, 90.0], [150.0, 90.0]);
    assert_eq!(rt.state.crop, START);
    assert!(node(&rt, "photo").is_disabled());
    change(&mut rt, |s| s.options.disabled = false);
    down(&mut rt, 100.0, 90.0);
    slide(&mut rt, 150.0, 90.0);
    change(&mut rt, |s| s.shown = false);
    up(&mut rt, 150.0, 90.0);
    change(&mut rt, |s| s.shown = true);
    rt.frame(0.0);
    assert_eq!(rt.state.asked, [] as [Reason; 0]);
    // The next press works.
    drag(&mut rt, [100.0, 90.0], [110.0, 90.0]);
    assert_eq!(rt.state.crop, Crop::new(120, 100, 200, 100));
}

#[test]
fn the_surface_has_a_role_a_name_and_a_value() {
    let rt = open();
    let node = node(&rt, "photo");
    assert_eq!(node.role(), Role::Group);
    assert_eq!(node.label(), Some("Photo"));
    assert_eq!(node.value(), Some("200 by 100 at 100, 100"));
    let keys = node.description().unwrap_or_default();
    assert!(keys.contains("Arrow keys move"), "{keys}");
}

#[test]
fn the_app_zooms_and_resets() {
    let mut rt = open();
    let area = rt.state.area();
    rt.update(|s, tx| s.on(area.zoom(Zoom::To(2.0)), tx));
    rt.frame(0.0);
    assert_eq!(rt.state.crop, Crop::new(150, 125, 100, 50));
    assert_eq!(said(&mut rt), [] as [&str; 0]);
    let area = rt.state.area();
    rt.update(|s, tx| s.on(area.reset(), tx));
    rt.frame(0.0);
    assert!((zoom(&rt) - 1.0).abs() < 0.001);
    assert_eq!(rt.state.crop, Crop::new(0, 0, 800, 600));
}
