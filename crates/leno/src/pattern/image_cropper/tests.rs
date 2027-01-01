// Adapted from the UI SDK tests and changed for Leno. See LICENSE-ui-sdk.
use super::*;

const PLAIN: Modifiers = Modifiers {
    shift: false,
    command: false,
    alt: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..PLAIN
};
const ALT: Modifiers = Modifiers { alt: true, ..PLAIN };

/// A cropper and a host that accepts.
struct Host {
    cropper: Cropper,
    crop: Crop,
    accept: bool,
    said: Option<String>,
}

impl Host {
    /// The image fills the surface, which starts at 10, 20.
    fn new(options: Options, surface: Point, crop: Crop) -> Self {
        let mut host = Self {
            cropper: Cropper::new(Options {
                padding: 0.0,
                ..options
            }),
            crop,
            accept: true,
            said: None,
        };
        host.on(Input::Surface([10.0, 20.0, surface[0], surface[1]]));
        host
    }

    fn on(&mut self, input: Input) -> Option<Reason> {
        let reply = self.cropper.on(input, self.crop);
        self.said = None;
        if reply.change.is_none() || self.accept {
            self.said = reply.say;
        }
        if let Some(change) = reply.change.filter(|_| self.accept) {
            self.crop = change.crop;
        }
        reply.change.map(|change| change.reason)
    }

    fn down(&mut self, x: f32, y: f32) {
        self.on(Input::Down {
            at: [x + 10.0, y + 20.0],
            button: Button::Primary,
        });
    }

    fn slide(&mut self, x: f32, y: f32) {
        self.on(Input::Move {
            at: [x + 10.0, y + 20.0],
            even: false,
        });
    }

    fn drag(&mut self, from: Point, to: Point) -> Option<Reason> {
        self.down(from[0], from[1]);
        self.slide(to[0], to[1]);
        self.on(Input::Up)
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) -> Option<Reason> {
        self.on(Input::Key(key, modifiers))
    }

    fn arrow(&mut self, arrow: Arrow, modifiers: Modifiers) -> Option<Reason> {
        self.key(Key::Arrow(arrow), modifiers)
    }

    fn wheel(&mut self, delta: f32, x: f32, y: f32) {
        self.on(Input::Wheel {
            delta: [0.0, delta],
            unit: Unit::Pixel,
            at: [x + 10.0, y + 20.0],
        });
    }

    fn frame(&self) -> Rect {
        self.cropper.frame(self.crop).unwrap_or_default()
    }
}

fn near(a: Rect, b: Rect, within: f32) {
    assert!(
        a.iter().zip(b).all(|(a, b)| (a - b).abs() <= within),
        "{a:?} is not near {b:?}"
    );
}

fn square(image: [u32; 2]) -> Options {
    Options {
        aspect: Some(1.0),
        ..Options::new(image)
    }
}

/// 800 by 600 pixels at half their size.
fn open(crop: Crop) -> Host {
    Host::new(Options::new([800, 600]), [400.0, 300.0], crop)
}

#[test]
fn the_largest_crop_is_in_the_middle_at_the_ratio_and_under_the_limit() {
    assert_eq!(square([400, 300]).largest(), Crop::new(50, 0, 300, 300));
    let free = Options::new([400, 300]);
    assert_eq!(free.largest(), Crop::new(0, 0, 400, 300));
    let capped = Options {
        max: [200, 1000],
        ..square([400, 300])
    };
    assert_eq!(capped.largest(), Crop::new(100, 50, 200, 200));
}

#[test]
fn a_crop_from_the_host_is_brought_inside_at_the_ratio_and_above_the_minimum() {
    let options = Options {
        min: [100, 100],
        ..square([800, 600])
    };
    let fitted = options.fit(Crop::new(700, 0, 400, 20));
    assert_eq!((fitted.width, fitted.height), (100, 100));
    assert!(fitted.x + fitted.width <= 800);
    let kept = Crop::new(100, 100, 200, 200);
    assert_eq!(options.fit(kept), kept);
    let free = Options::new([800, 600]);
    assert_eq!(
        free.fit(Crop::new(1000, 0, 200, 100)),
        Crop::new(600, 0, 200, 100)
    );
}

#[test]
fn every_crop_is_whole_inside_the_image_and_settled() {
    for image in [[1, 1], [3, 1000], [101, 67], [4032, 3024], [6000, 17]] {
        for aspect in [None, Some(1.0), Some(16.0 / 9.0), Some(0.3), Some(40.0)] {
            let options = Options {
                aspect,
                ..Options::new(image)
            };
            for from in [
                Crop::new(0, 0, 0, 0),
                Crop::new(5, 9, 33, 7),
                Crop::new(u32::MAX, 3, 9000, 1),
                options.largest(),
            ] {
                let crop = options.fit(from);
                assert!(crop.width > 0 && crop.height > 0, "{image:?} {aspect:?}");
                assert!(crop.x + crop.width <= image[0], "{crop} in {image:?}");
                assert!(crop.y + crop.height <= image[1], "{crop} in {image:?}");
                assert_eq!(options.fit(crop), crop, "{image:?} {aspect:?}");
            }
        }
    }
}

#[test]
fn bad_numbers_change_nothing() {
    let crop = Crop::new(10, 10, 100, 100);
    for aspect in [f32::NAN, 0.0, -1.0, f32::INFINITY] {
        let options = Options {
            aspect: Some(aspect),
            ..Options::new([800, 600])
        };
        assert_eq!(options.fit(crop), crop);
    }
    let mut host = open(crop);
    for zoom in [f32::NAN, f32::INFINITY] {
        assert_eq!(host.on(Input::Zoom(Zoom::To(zoom))), None);
    }
    assert_eq!(host.crop, crop);
}

#[test]
fn a_drag_inside_moves_the_frame_and_stops_at_the_image() {
    let mut host = open(Crop::new(100, 100, 200, 100));
    assert_eq!(host.drag([100.0, 75.0], [110.0, 80.0]), Some(Reason::Move));
    assert_eq!(host.crop, Crop::new(120, 110, 200, 100));
    assert_eq!(host.said.as_deref(), Some("Crop 200 by 100 at 120, 110."));
    host.drag([100.0, 75.0], [900.0, 900.0]);
    assert_eq!(host.crop, Crop::new(600, 500, 200, 100));
}

#[test]
fn a_press_that_does_not_move_is_no_drag() {
    let mut host = open(Crop::new(100, 100, 200, 100));
    assert_eq!(host.drag([100.0, 75.0], [101.0, 76.0]), None);
    assert_eq!(host.said, None);
    assert!(!host.cropper.is_pressed());
}

#[test]
fn edges_and_corners_resize_and_the_far_edge_stays() {
    let start = Crop::new(200, 200, 200, 200);
    for (from, to, crop) in [
        ([200.0, 150.0], [225.0, 190.0], [200, 200, 250, 200]),
        ([100.0, 150.0], [90.0, 150.0], [180, 200, 220, 200]),
        ([150.0, 100.0], [150.0, 110.0], [200, 220, 200, 180]),
        ([200.0, 200.0], [210.0, 220.0], [200, 200, 220, 240]),
        ([100.0, 100.0], [-90.0, 80.0], [0, 160, 400, 240]),
    ] {
        let mut host = open(start);
        assert_eq!(host.drag(from, to), Some(Reason::Resize));
        let [x, y, w, h] = crop;
        assert_eq!(host.crop, Crop::new(x, y, w, h));
    }
}

#[test]
fn a_ratio_holds_from_every_handle() {
    let options = Options {
        aspect: Some(16.0 / 9.0),
        min: [32, 18],
        ..Options::new([800, 600])
    };
    for handle in Handle::AROUND {
        let crop = options.fit(Crop::new(300, 200, 160, 90));
        for by in [[7.0, 13.0], [-31.0, 5.0], [400.0, 400.0], [-400.0, -400.0]] {
            let mut host = Host::new(options, [400.0, 300.0], crop);
            let [x, y] = handle.point(host.frame());
            host.drag([x, y], [x + by[0], y + by[1]]);
            let Crop {
                x,
                y,
                width,
                height,
            } = host.crop;
            let off = f64::from(width) * 9.0 / 16.0 - f64::from(height);
            assert!(off.abs() <= 1.0, "{handle:?} {by:?} {}", host.crop);
            assert!(width >= 32 && x + width <= 800 && y + height <= 600);
        }
    }
}

#[test]
fn shift_keeps_the_shape_of_a_free_frame() {
    let mut host = open(Crop::new(100, 100, 200, 100));
    host.down(150.0, 100.0);
    host.on(Input::Move {
        at: [210.0, 130.0],
        even: true,
    });
    host.on(Input::Up);
    assert_eq!(host.crop.width, host.crop.height * 2);
    assert!(host.crop.width > 200);
}

#[test]
fn a_press_beside_the_frame_draws_a_new_one_only_if_allowed() {
    let start = Crop::new(0, 0, 100, 100);
    let mut host = open(start);
    assert_eq!(host.drag([200.0, 200.0], [300.0, 250.0]), None);
    assert_eq!(host.crop, start);

    host.cropper.options.draw = true;
    assert_eq!(
        host.drag([300.0, 250.0], [200.0, 200.0]),
        Some(Reason::Draw)
    );
    assert_eq!(host.crop, Crop::new(400, 400, 200, 100));

    host.cropper.options.aspect = Some(1.0);
    host.cropper.options.min = [80, 80];
    host.drag([20.0, 20.0], [24.0, 21.0]);
    assert_eq!(host.crop, Crop::new(40, 40, 80, 80));
    // Too close to the corner for the smallest frame, which moves inside.
    host.drag([395.0, 295.0], [399.0, 299.0]);
    assert_eq!(host.crop, Crop::new(720, 520, 80, 80));
}

#[test]
fn zooming_keeps_the_frame_on_screen_and_the_crop_inside() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    let frame = host.frame();
    assert_eq!(host.on(Input::Zoom(Zoom::To(2.0))), Some(Reason::Zoom));
    assert_eq!(host.crop, Crop::new(300, 250, 200, 100));
    near(host.frame(), frame, 0.01);
    assert_eq!(host.said, None);
    near([host.cropper.zoom(host.crop); 4], [2.0; 4], 0.001);
}

#[test]
fn a_wheel_zooms_around_the_pointer() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    let before = host.frame();
    for _ in 0..20 {
        host.wheel(-20.0, 100.0, 100.0);
    }
    // The top left of the frame was under the pointer and still is.
    assert_eq!([host.crop.x, host.crop.y], [200, 200]);
    assert!(host.crop.width <= 40);
    near(host.frame(), before, 5.0);
    for _ in 0..30 {
        host.wheel(20.0, 100.0, 100.0);
    }
    assert_eq!(host.crop, Crop::new(200, 200, 400, 200));
}

#[test]
fn zooming_back_gives_the_same_crop() {
    let start = Crop::new(101, 67, 337, 189);
    let options = Options {
        aspect: Some(16.0 / 9.0),
        min: [30, 30],
        ..Options::new([801, 601])
    };
    let mut host = Host::new(options, [397.0, 291.0], start);
    for to in [1.3, 2.9, 7.7, 9.9, 4.1, 1.01, 1.0] {
        host.on(Input::Zoom(Zoom::To(to)));
    }
    assert_eq!(host.crop, start);
}

#[test]
fn a_frame_of_one_size_follows_the_image() {
    let options = Options {
        min: [200, 200],
        max: [200, 200],
        ..Options::new([800, 600])
    };
    let mut host = Host::new(options, [400.0, 300.0], Crop::new(300, 200, 200, 200));
    near(host.frame(), [150.0, 100.0, 100.0, 100.0], 0.01);
    assert_eq!(host.on(Input::Zoom(Zoom::To(2.0))), None);
    near(host.frame(), [100.0, 50.0, 200.0, 200.0], 0.01);
    // The surface is 300 high, and so is the frame at most.
    host.on(Input::Zoom(Zoom::To(10.0)));
    near(host.frame(), [50.0, 0.0, 300.0, 300.0], 0.01);
    near([host.cropper.max_zoom(); 4], [3.0; 4], 0.001);
}

#[test]
fn a_pinch_zooms_and_says_nothing_until_the_keys_do() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    host.on(Input::Magnify {
        factor: 2.0,
        at: [210.0, 170.0],
    });
    assert_eq!(host.crop, Crop::new(300, 250, 200, 100));
    assert_eq!(host.said, None);
    host.key(Key::Char('-'), PLAIN);
    assert_eq!(
        host.said.as_deref(),
        Some("Zoom 160%. Crop 250 by 125 at 275, 238.")
    );
}

#[test]
fn a_drag_beside_the_frame_moves_a_closer_image_under_it() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    host.on(Input::Zoom(Zoom::To(2.0)));
    let frame = host.frame();
    assert_eq!(host.drag([10.0, 10.0], [30.0, 0.0]), Some(Reason::Pan));
    assert_eq!(host.crop, Crop::new(280, 260, 200, 100));
    near(host.frame(), frame, 0.01);
    // The image stops at its edge, and the frame does not see past it.
    host.drag([10.0, 10.0], [900.0, 10.0]);
    assert_eq!(host.crop, Crop::new(100, 260, 200, 100));
    near(host.frame(), frame, 0.01);
}

#[test]
fn space_and_the_middle_button_move_the_image_from_anywhere() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    host.cropper.options.draw = true;
    host.on(Input::Zoom(Zoom::To(2.0)));
    host.key(Key::Space, PLAIN);
    assert_eq!(host.cropper.cursor([210.0, 170.0], host.crop), Cursor::Grab);
    assert_eq!(host.drag([200.0, 150.0], [210.0, 150.0]), Some(Reason::Pan));
    host.on(Input::SpaceUp);
    assert_eq!(
        host.drag([200.0, 150.0], [210.0, 150.0]),
        Some(Reason::Move)
    );
    host.on(Input::Down {
        at: [210.0, 170.0],
        button: Button::Middle,
    });
    host.slide(220.0, 150.0);
    assert_eq!(host.on(Input::Up), Some(Reason::Pan));
}

#[test]
fn a_finger_beside_the_frame_scrolls_the_page_when_there_is_nothing_to_move() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    let press = Input::Down {
        at: [15.0, 25.0],
        button: Button::Touch,
    };
    assert!(!host.cropper.on(press, host.crop).handled);
    host.on(Input::Zoom(Zoom::To(2.0)));
    assert!(host.cropper.on(press, host.crop).handled);
}

#[test]
fn escape_and_a_lost_pointer_put_the_drag_back() {
    let start = Crop::new(200, 200, 400, 200);
    for end in [Input::Key(Key::Escape, PLAIN), Input::Cancel] {
        let mut host = open(start);
        host.down(200.0, 150.0);
        host.slide(230.0, 150.0);
        assert!(host.cropper.is_dragging());
        assert_ne!(host.cropper.crop(start), start);
        assert_eq!(host.on(end), None);
        assert_eq!(host.said.as_deref(), Some("Cancelled."));
        assert_eq!(host.cropper.crop(start), start);
        assert_eq!(host.on(Input::Up), None);
    }
    let mut host = open(start);
    host.on(Input::Zoom(Zoom::To(2.0)));
    let (crop, image) = (host.crop, host.cropper.image(host.crop));
    host.down(10.0, 10.0);
    host.slide(60.0, 60.0);
    assert_ne!(host.cropper.image(crop), image);
    host.key(Key::Escape, PLAIN);
    assert_eq!(host.crop, crop);
    near(
        host.cropper.image(crop).unwrap_or_default(),
        image.unwrap_or_default(),
        0.01,
    );
    // Escape is free for a dialog around it again.
    assert!(!host.cropper.takes(Key::Escape, PLAIN));
}

#[test]
fn arrows_move_by_a_point_on_screen_or_a_pixel() {
    let mut host = open(Crop::new(100, 100, 100, 100));
    assert_eq!(host.arrow(Arrow::Right, PLAIN), Some(Reason::Move));
    host.arrow(Arrow::Down, SHIFT);
    assert_eq!(host.crop, Crop::new(102, 120, 100, 100));
    for _ in 0..10 {
        host.arrow(Arrow::Left, SHIFT);
    }
    assert_eq!(host.crop, Crop::new(0, 120, 100, 100));
    assert_eq!(host.arrow(Arrow::Left, PLAIN), None);
    assert!(host.cropper.takes(Key::Arrow(Arrow::Left), PLAIN));

    host.on(Input::Zoom(Zoom::To(4.0)));
    let x = host.crop.x;
    host.arrow(Arrow::Right, PLAIN);
    assert_eq!(host.crop.x, x + 1);
}

#[test]
fn alt_and_arrows_resize_and_make_room_at_the_edge() {
    let mut host = open(Crop::new(700, 100, 100, 100));
    assert_eq!(host.arrow(Arrow::Right, ALT), Some(Reason::Resize));
    assert_eq!(host.crop, Crop::new(698, 100, 102, 100));
    host.arrow(Arrow::Up, Modifiers { shift: true, ..ALT });
    assert_eq!(host.crop, Crop::new(698, 100, 102, 80));
    host.cropper.options.aspect = Some(1.0);
    host.crop = Crop::new(0, 0, 100, 100);
    host.arrow(Arrow::Down, ALT);
    assert_eq!(host.crop, Crop::new(0, 0, 102, 102));
    for _ in 0..100 {
        host.arrow(Arrow::Right, Modifiers { shift: true, ..ALT });
    }
    assert_eq!(host.crop, Crop::new(0, 0, 600, 600));
}

#[test]
fn home_resets_and_zero_shows_the_whole_image() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    for _ in 0..3 {
        host.key(Key::Char('+'), PLAIN);
    }
    near([host.cropper.percent(host.crop); 4], [195.0; 4], 0.01);
    host.key(Key::Char('0'), PLAIN);
    assert_eq!(host.crop, Crop::new(200, 200, 400, 200));
    host.key(Key::Char('+'), PLAIN);
    assert_eq!(host.key(Key::Home, PLAIN), Some(Reason::Reset));
    assert_eq!(host.crop, Crop::new(0, 0, 800, 600));
    assert_eq!(
        host.said.as_deref(),
        Some("Reset. Crop 800 by 600 at 0, 0.")
    );
    near([host.cropper.zoom(host.crop); 4], [1.0; 4], 0.001);
    assert_eq!(host.key(Key::Home, PLAIN), None);
    assert_eq!(host.said, None);
}

#[test]
fn a_refused_change_leaves_the_crop_in_view() {
    let start = Crop::new(0, 0, 400, 300);
    let mut host = open(start);
    host.accept = false;
    assert_eq!(host.drag([100.0, 75.0], [150.0, 75.0]), Some(Reason::Move));
    assert_eq!((host.cropper.crop(start), host.said.clone()), (start, None));
    for _ in 0..20 {
        host.wheel(-50.0, 300.0, 200.0);
    }
    let [x, y, w, h] = host.frame();
    assert!(x > -0.1 && y > -0.1 && x + w < 400.1 && y + h < 300.1);
}

#[test]
fn a_crop_that_the_host_sets_comes_into_view() {
    let mut host = open(Crop::new(0, 0, 100, 100));
    host.on(Input::Zoom(Zoom::To(4.0)));
    host.crop = Crop::new(700, 500, 100, 100);
    near(host.frame(), [200.0, 100.0, 200.0, 200.0], 0.01);
    host.crop = Crop::new(0, 0, 800, 600);
    near(host.frame(), [0.0, 0.0, 400.0, 300.0], 0.01);
}

#[test]
fn a_frame_dragged_out_of_view_comes_back_into_it() {
    let mut host = open(Crop::new(0, 0, 400, 400));
    host.on(Input::Zoom(Zoom::To(2.0)));
    host.down(100.0, 100.0);
    host.slide(350.0, 100.0);
    assert!(host.frame()[0] + host.frame()[2] > 400.0);
    host.on(Input::Up);
    let [x, _, w, _] = host.frame();
    near([x + w; 4], [400.0; 4], 0.01);
}

#[test]
fn nothing_works_while_disabled_or_without_an_image() {
    let start = Crop::new(100, 100, 200, 100);
    let mut host = open(start);
    host.down(100.0, 75.0);
    host.slide(150.0, 75.0);
    host.cropper.options.disabled = true;
    assert_eq!(host.cropper.crop(start), start);
    let arrow = Input::Key(Key::Arrow(Arrow::Left), PLAIN);
    assert!(!host.cropper.on(arrow, start).handled);
    assert!(!host.cropper.is_pressed());
    assert_eq!(host.on(Input::Up), None);
    assert!(!host.cropper.takes(Key::Arrow(Arrow::Left), PLAIN));
    assert!(host.cropper.frame(start).is_some());

    let empty = Host::new(Options::new([0, 0]), [400.0, 300.0], start);
    assert_eq!(empty.cropper.frame(start), None);
    assert_eq!(Options::new([0, 0]).largest().x, 0);
    let small = Host::new(Options::new([10, 10]), [0.0, 0.0], start);
    assert_eq!(small.cropper.frame(start), None);
}

#[test]
fn a_new_size_keeps_what_shows() {
    let mut host = open(Crop::new(200, 200, 400, 200));
    host.on(Input::Zoom(Zoom::To(2.0)));
    let crop = host.crop;
    host.on(Input::Surface([10.0, 20.0, 800.0, 600.0]));
    near(host.frame(), [200.0, 200.0, 400.0, 200.0], 0.01);
    assert_eq!(host.crop, crop);
}

#[test]
fn the_cursor_shows_what_a_press_would_do() {
    let mut host = open(Crop::new(200, 200, 200, 200));
    let over = |host: &Host, x: f32, y: f32| host.cropper.cursor([x + 10.0, y + 20.0], host.crop);
    assert_eq!(over(&host, 150.0, 150.0), Cursor::Grab);
    assert_eq!(
        over(&host, 200.0, 150.0),
        Cursor::Resize(resize::Cursor::Horizontal)
    );
    assert_eq!(
        over(&host, 200.0, 200.0),
        Cursor::Resize(resize::Cursor::NorthWestSouthEast)
    );
    assert_eq!(over(&host, 20.0, 20.0), Cursor::Arrow);
    host.cropper.options.draw = true;
    assert_eq!(over(&host, 20.0, 20.0), Cursor::Cross);
    host.down(150.0, 150.0);
    assert_eq!(over(&host, 20.0, 20.0), Cursor::Grabbing);
}
