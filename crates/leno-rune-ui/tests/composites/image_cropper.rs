use crate::support::{center, chord, click, close, focused, node, press, rect};
use leno_rune_ui::{
    ImageCropper, Theme,
    image_cropper::{Crop, Event, Model, Options},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Mods, Runtime, Tx, col, el};

const START: Crop = Crop::new(100, 100, 200, 100);

struct App {
    style: Theme,
    dir: Direction,
    model: Model,
    options: Options,
    crop: Crop,
    round: bool,
    controls: bool,
    accept: bool,
}

impl App {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let asked = self.model.on(event, self.crop, tx);
        if let Some(asked) = asked.filter(|_| self.accept) {
            self.crop = asked.accept(tx).crop;
        }
    }

    fn zoom(&self) -> f32 {
        self.model.zoom(self.crop, self.options)
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let cropper = ImageCropper::new(s.style, "photo", "Photo", el(), s.options)
        .round(s.round)
        .controls(s.controls)
        .rtl(s.dir == Direction::Rtl)
        .build(&s.model, s.crop, App::on);
    col().dir(s.dir).size(424.0, 360.0).child(cropper)
}

fn open() -> Runtime<App> {
    open_on(Direction::Ltr)
}

fn open_on(dir: Direction) -> Runtime<App> {
    let app = App {
        style: theme(false),
        dir,
        model: Model::new("photo"),
        options: Options::new([800, 600]),
        crop: START,
        round: false,
        controls: true,
        accept: true,
    };
    let mut rt = Runtime::new(app, view, (424.0, 360.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn change(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    rt.frame(0.0);
    rt.frame(0.0);
}

fn down(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
}

fn slide(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

fn up(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn people_drag_what_they_see_and_get_lines_meanwhile() {
    let mut rt = open();
    let frame = rect(&rt, "photo-frame");
    assert!(rt.presented("photo-thirds").is_none());
    let (x, y) = center(&rt, "photo-frame");
    down(&mut rt, (x, y));
    slide(&mut rt, (x + 20.0, y + 10.0));
    assert!(rt.presented("photo-thirds").is_some());
    assert!((rect(&rt, "photo-frame")[0] - frame[0] - 20.0).abs() < 1.0);
    assert_eq!(rt.state.crop, START);
    assert_ne!(rt.state.model.crop(START, rt.state.options), START);
    up(&mut rt, (x + 20.0, y + 10.0));
    assert!(rt.presented("photo-thirds").is_none());
    let crop = rt.state.crop;
    assert!(crop.x > 100 && crop.y > 100 && crop.width == 200);
    // The corner that people see is the one that they drag.
    let [x, y, w, h] = rect(&rt, "photo-frame");
    let corner = (x + w, y + h);
    down(&mut rt, corner);
    slide(&mut rt, (corner.0 + 20.0, corner.1 + 20.0));
    up(&mut rt, (corner.0 + 20.0, corner.1 + 20.0));
    let wider = rt.state.crop;
    assert_eq!((wider.x, wider.y), (crop.x, crop.y));
    assert!(wider.width > 200 && wider.height > 100);
}

#[test]
fn the_controls_zoom_and_reset() {
    let mut rt = open();
    let frame = rect(&rt, "photo-frame");
    click(&mut rt, "photo-in");
    assert!((rt.state.zoom() - 1.25).abs() < 0.001);
    assert_eq!(rt.state.crop.width, 160);
    assert!((rect(&rt, "photo-frame")[2] - frame[2]).abs() < 1.0);
    click(&mut rt, "photo-out");
    assert_eq!(rt.state.crop, START);
    // The slider says and sets the same zoom.
    click(&mut rt, "photo-zoom");
    let zoom = rt.state.zoom();
    assert!((3.0..3.4).contains(&zoom), "{zoom}");
    let percent = format!("{}%", (zoom * 100.0).round());
    let thumb = node(&rt, "photo-zoom-thumb-0");
    assert_eq!(thumb.label(), Some("Zoom"));
    assert_eq!(thumb.value(), Some(&*percent));
    press(&mut rt, Key::Right);
    assert!(rt.state.zoom() > zoom);
    click(&mut rt, "photo-reset");
    assert!((rt.state.zoom() - 1.0).abs() < 0.001);
    assert_eq!(rt.state.crop, Crop::new(0, 0, 800, 600));
    change(&mut rt, |s| s.controls = false);
    rt.frame(1.0);
    assert!(rt.presented("photo-in").is_none());
}

#[test]
fn keys_work_on_the_image_and_the_parts_have_names() {
    let mut rt = open();
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "photo-surface");
    chord(&mut rt, Key::Right, Mods::SHIFT);
    assert!(rt.state.crop.x > 100);
    let crop = rt.state.crop.to_string();
    assert_eq!(node(&rt, "photo-surface").value(), Some(&*crop));
    for (part, name) in [
        ("photo-surface", "Photo"),
        ("photo-in", "Zoom in"),
        ("photo-out", "Zoom out"),
    ] {
        assert_eq!(node(&rt, part).label(), Some(name));
    }
}

#[test]
fn a_refused_crop_goes_back() {
    let mut rt = open();
    rt.state.accept = false;
    let frame = rect(&rt, "photo-frame");
    let (x, y) = center(&rt, "photo-frame");
    down(&mut rt, (x, y));
    slide(&mut rt, (x + 40.0, y));
    up(&mut rt, (x + 40.0, y));
    assert!(close(rect(&rt, "photo-frame")[0], frame[0]));
    assert_eq!(rt.state.crop, START);
}

#[test]
fn a_disabled_cropper_only_shows() {
    let mut rt = open();
    change(&mut rt, |s| s.options.disabled = true);
    let (x, y) = center(&rt, "photo-frame");
    down(&mut rt, (x, y));
    slide(&mut rt, (x + 40.0, y));
    up(&mut rt, (x + 40.0, y));
    for part in ["photo-in", "photo-reset", "photo-zoom"] {
        click(&mut rt, part);
    }
    assert_eq!(rt.state.crop, START);
    assert!((rt.state.zoom() - 1.0).abs() < 0.001);
}

#[test]
fn controls_mirror_and_a_round_dark_cropper_draws() {
    let rt = open();
    let left = |rt: &Runtime<App>, part| rect(rt, part)[0];
    assert!(left(&rt, "photo-out") < left(&rt, "photo-in"));
    let frame = rect(&rt, "photo-frame");
    let mut rt = open_on(Direction::Rtl);
    change(&mut rt, |s| (s.round, s.style) = (true, theme(true)));
    assert!(left(&rt, "photo-out") > left(&rt, "photo-in"));
    assert!(left(&rt, "photo-in") > left(&rt, "photo-reset"));
    // The slider starts next to the button that zooms out.
    assert!(left(&rt, "photo-zoom-thumb-0") > left(&rt, "photo-zoom") + 50.0);
    assert!(close(rect(&rt, "photo-frame")[0], frame[0]));
}

#[test]
fn a_drag_that_was_disabled_does_not_come_back() {
    let mut rt = open();
    let frame = rect(&rt, "photo-frame");
    let (x, y) = center(&rt, "photo-frame");
    down(&mut rt, (x, y));
    slide(&mut rt, (x + 40.0, y));
    change(&mut rt, |s| s.options.disabled = true);
    rt.frame(1.0);
    assert!(rt.presented("photo-thirds").is_none());
    assert!(close(rect(&rt, "photo-frame")[0], frame[0]));
    up(&mut rt, (x + 40.0, y));
    change(&mut rt, |s| s.options.disabled = false);
    rt.frame(1.0);
    assert!(rt.presented("photo-thirds").is_none());
    assert!(close(rect(&rt, "photo-frame")[0], frame[0]));
    assert_eq!(rt.state.crop, START);
}

#[test]
fn a_new_model_on_the_same_surface_shows_its_image() {
    let mut rt = open();
    let frame = rect(&rt, "photo-frame");
    change(&mut rt, |s| s.model = Model::new("photo"));
    assert_eq!(rect(&rt, "photo-frame"), frame);
    click(&mut rt, "photo-in");
    assert!((rt.state.zoom() - 1.25).abs() < 0.001);
}
