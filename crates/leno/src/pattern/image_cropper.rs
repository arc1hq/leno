// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/image-cropper.md")]

#[cfg(test)]
mod tests;

mod crop;

pub use super::canvas::Button;
pub use crate::behavior::{
    resize::Handle,
    roving::{Arrow, Modifiers},
    viewport::Unit,
};
use crate::{
    Point, Rect,
    behavior::{
        drag, resize,
        viewport::{self, Padding, Transform, Viewport},
    },
};
pub use crop::{Crop, Options};

/// How much further an arrow goes with Shift.
const LARGE: f32 = 10.0;

/// What is under a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// An edge or corner of the frame.
    Handle(Handle),
    /// Inside the frame.
    Frame,
    Outside,
}

/// What the pointer should look like over the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Grab,
    Grabbing,
    /// A drag from here draws a new frame.
    Cross,
    Resize(resize::Cursor),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Arrow(Arrow),
    Home,
    Space,
    Escape,
    Char(char),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    In,
    Out,
    /// Show the whole image.
    Whole,
    /// Where 1 shows the whole image. Nothing is announced, since a slider
    /// speaks for itself.
    To(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// Where the image shows, in the same coordinates as the pointer.
    Surface(Rect),
    Down {
        at: Point,
        button: Button,
    },
    Move {
        at: Point,
        /// Keep the shape while resizing, or draw a square.
        even: bool,
    },
    Up,
    /// The pointer was taken away.
    Cancel,
    Wheel {
        /// Positive scrolls down and right.
        delta: Point,
        unit: Unit,
        at: Point,
    },
    /// One step of a pinch that the system recognized.
    Magnify {
        factor: f32,
        at: Point,
    },
    Key(Key, Modifiers),
    /// The space bar went up, or the surface lost the keyboard.
    SpaceUp,
    Zoom(Zoom),
    /// Go back to the largest crop and the whole image.
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Move,
    Resize,
    Draw,
    /// The image moved under the frame.
    Pan,
    Zoom,
    Reset,
}

/// A crop that people asked for. The host owns the crop, and refuses by leaving
/// it as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub crop: Crop,
    pub reason: Reason,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    /// The cropper used the input. Leave the others to the elements around it.
    pub handled: bool,
    pub change: Option<Change>,
    /// What a screen reader should say, once the host accepted the change.
    pub say: Option<String>,
}

/// What the surface shows: a zoom from 1, and the part of the image in the
/// middle, from 0 to 1 on each axis. It means the same at any size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    zoom: f32,
    center: Point,
}

const WHOLE: Look = Look {
    zoom: 1.0,
    center: [0.5; 2],
};

impl Look {
    /// Whether part of the image is out of view.
    fn is_closer(self) -> bool {
        self.zoom > 1.001
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Frame,
    Handle(Handle),
    /// From this point of the image.
    Draw(Point),
    Image,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    held: Held,
    at: Point,
    from: Crop,
    look: Look,
    draft: Option<Crop>,
}

/// Zooms at one place, each measured from the first. So zooming back gives the
/// same crop, whatever was rounded on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Series {
    at: Option<Point>,
    start: Crop,
    from: Rect,
    look: Look,
    /// Where it came to, before and after rounding.
    exact: Rect,
    last: Crop,
}

/// What one image cropper shows and holds. The crop itself stays with the host,
/// which passes it with every call.
#[derive(Clone, Debug)]
pub struct Cropper {
    pub options: Options,
    surface: Rect,
    look: Look,
    press: Option<Press>,
    series: Option<Series>,
    space: bool,
}

impl Cropper {
    pub fn new(options: Options) -> Self {
        Self {
            options,
            surface: [0.0; 4],
            look: WHOLE,
            press: None,
            series: None,
            space: false,
        }
    }

    pub fn surface(&self) -> Rect {
        self.surface
    }

    /// The crop to show now, which a drag may be changing.
    pub fn crop(&self, crop: Crop) -> Crop {
        let draft = self.held().and_then(|press| press.draft);
        draft.unwrap_or_else(|| self.options.fit(crop))
    }

    /// Where the frame is, relative to the top left of the surface. `None`
    /// before the image and the surface have a size.
    pub fn frame(&self, crop: Crop) -> Option<Rect> {
        Some(place(&self.view(crop)?, self.crop(crop).rect()))
    }

    /// Where the whole image is, relative to the top left of the surface.
    pub fn image(&self, crop: Crop) -> Option<Rect> {
        let [w, h] = self.options.size();
        Some(place(&self.view(crop)?, [0.0, 0.0, w, h]))
    }

    /// The zoom, where 1 shows the whole image.
    pub fn zoom(&self, crop: Crop) -> f32 {
        self.view(crop)
            .and_then(|view| self.look_of(&view))
            .map_or(1.0, |look| look.zoom)
    }

    /// The zoom in whole percent.
    pub fn percent(&self, crop: Crop) -> f32 {
        (self.zoom(crop) * 100.0).round()
    }

    /// How far the image zooms in now. The smallest frame always fits on the
    /// surface.
    pub fn max_zoom(&self) -> f32 {
        let Some(base) = self.base() else {
            return 1.0;
        };
        let (least, _) = self.options.sizes(self.options.ratio());
        let room = self.room();
        let most = self.options.max_zoom;
        most.min(room[0] / least[0] / base)
            .min(room[1] / least[1] / base)
            .max(1.0)
    }

    /// Whether a pointer changes the crop now. Show lines at the thirds.
    pub fn is_dragging(&self) -> bool {
        self.held().is_some_and(|press| press.draft.is_some())
    }

    /// Whether a pointer holds something, even before it moved.
    pub fn is_pressed(&self) -> bool {
        self.held().is_some()
    }

    fn held(&self) -> Option<Press> {
        self.press.filter(|_| !self.options.disabled)
    }

    /// Find what a press at a point would take. Corners win over edges.
    pub fn target(&self, at: Point, touch: bool, crop: Crop) -> Target {
        let Some([x, y, w, h]) = self.frame(crop) else {
            return Target::Outside;
        };
        let frame = [x + self.surface[0], y + self.surface[1], w, h];
        let reach = self.options.reach * if touch { 2.0 } else { 1.0 };
        let over = |area: Rect| (0..2).all(|i| at[i] >= area[i] && at[i] <= area[i] + area[i + 2]);
        let mut handles = Handle::AROUND.into_iter().rev();
        if let Some(handle) = handles.find(|handle| over(handle.area(frame, reach))) {
            Target::Handle(handle)
        } else if over(frame) {
            Target::Frame
        } else {
            Target::Outside
        }
    }

    pub fn cursor(&self, at: Point, crop: Crop) -> Cursor {
        if self.options.disabled || self.base().is_none() {
            return Cursor::Arrow;
        }
        match self.press.map(|press| press.held) {
            Some(Held::Frame | Held::Image) => return Cursor::Grabbing,
            Some(Held::Handle(handle)) => return Cursor::Resize(handle.cursor()),
            Some(Held::Draw(_)) => return Cursor::Cross,
            None => {}
        }
        if self.space {
            return Cursor::Grab;
        }
        match self.target(at, false, crop) {
            Target::Handle(handle) => Cursor::Resize(handle.cursor()),
            Target::Frame => Cursor::Grab,
            Target::Outside if self.options.draw => Cursor::Cross,
            Target::Outside if self.look.is_closer() => Cursor::Grab,
            Target::Outside => Cursor::Arrow,
        }
    }

    /// Whether the cropper uses a key now.
    pub fn takes(&self, key: Key, modifiers: Modifiers) -> bool {
        if self.options.disabled || self.base().is_none() {
            return false;
        }
        if self.press.is_some() {
            return true;
        }
        let plain = !modifiers.command && !modifiers.alt;
        match key {
            Key::Arrow(_) => !modifiers.command,
            Key::Home | Key::Space => plain,
            Key::Char(char) => plain && "+=-_0".contains(char),
            Key::Escape => false,
        }
    }

    pub fn on(&mut self, input: Input, crop: Crop) -> Reply {
        if let Input::Surface(rect) = input {
            self.surface = rect;
            return used();
        }
        if self.options.disabled || self.base().is_none() {
            self.press = None;
            self.space = false;
            return Reply::default();
        }
        let crop = self.options.fit(crop);
        if self.press.is_none()
            && let Some(look) = self.view(crop).and_then(|view| self.look_of(&view))
        {
            // Keep what was brought into view for a crop that changed.
            self.look = look;
        }
        match input {
            Input::Surface(_) => used(),
            Input::Down { at, button } => self.down(at, button, crop),
            Input::Move { at, even } => self.drag(at, even),
            Input::Up => self.up(),
            Input::Cancel => self.cancel(),
            Input::Wheel { delta, unit, at } => self.pinch(
                viewport::Input::Wheel {
                    delta,
                    unit,
                    zoom: true,
                    at,
                },
                at,
                crop,
            ),
            Input::Magnify { factor, at } => {
                self.pinch(viewport::Input::Magnify { factor, at }, at, crop)
            }
            Input::Key(key, modifiers) => self.key(key, modifiers, crop),
            Input::SpaceUp => {
                self.space = false;
                used()
            }
            Input::Zoom(zoom) => self.step(zoom, crop),
            Input::Reset => self.reset(crop),
        }
    }

    fn down(&mut self, at: Point, button: Button, crop: Crop) -> Reply {
        let Some(view) = self.view(crop).filter(|_| self.press.is_none()) else {
            return Reply::default();
        };
        let touch = button == Button::Touch;
        let pans = self.look.is_closer();
        let held = match self.target(at, touch, crop) {
            _ if self.space || button == Button::Middle => Held::Image,
            Target::Handle(handle) => Held::Handle(handle),
            Target::Frame => Held::Frame,
            Target::Outside if self.options.draw => Held::Draw(self.spot(&view, at)),
            // With nothing to move, a finger scrolls the page.
            Target::Outside if touch && !pans => return Reply::default(),
            Target::Outside => Held::Image,
        };
        self.press = Some(Press {
            held,
            at,
            from: crop,
            look: self.look,
            draft: None,
        });
        used()
    }

    fn drag(&mut self, at: Point, even: bool) -> Reply {
        let Some(press) = self.press else {
            return Reply::default();
        };
        let far = press.draft.is_some() || drag::threshold(press.at, at, drag::THRESHOLD);
        let Some(view) = self.project(press.look, None).filter(|_| far) else {
            return used();
        };
        let Transform { offset, zoom } = view.transform();
        let by: Point = std::array::from_fn(|i| (at[i] - press.at[i]) / zoom);
        let options = self.options;
        let from = press.from.rect();
        let draft = match press.held {
            Held::Frame => options.moved(press.from, [from[0] + by[0], from[1] + by[1]]),
            Held::Handle(handle) => {
                let own = even.then(|| from[2] / from[3]);
                let aspect = options.ratio().or(own);
                let rect = options.resize(from, handle, by, aspect, true);
                options.whole(rect, handle, aspect)
            }
            Held::Draw([x, y]) => {
                let handle = match (by[0] < 0.0, by[1] < 0.0) {
                    (false, false) => Handle::SouthEast,
                    (true, false) => Handle::SouthWest,
                    (false, true) => Handle::NorthEast,
                    (true, true) => Handle::NorthWest,
                };
                let aspect = options.ratio().or(even.then_some(1.0));
                let rect = options.resize([x, y, 0.0, 0.0], handle, by, aspect, true);
                options.whole(rect, handle, aspect)
            }
            Held::Image => {
                let size = options.size();
                let center = std::array::from_fn(|i| press.look.center[i] - by[i] / size[i]);
                let Some(next) = self.project(
                    Look {
                        center,
                        ..press.look
                    },
                    None,
                ) else {
                    return used();
                };
                self.look = self.look_of(&next).unwrap_or(press.look);
                // The image stops at its edges, and so does what the frame sees.
                let now = next.transform().offset;
                let to = std::array::from_fn(|i| from[i] - (now[i] - offset[i]) / zoom);
                options.moved(press.from, to)
            }
        };
        self.press = Some(Press {
            draft: Some(draft),
            ..press
        });
        used()
    }

    fn up(&mut self) -> Reply {
        let Some(press) = self.press.take() else {
            return Reply::default();
        };
        let reason = match press.held {
            Held::Frame => Reason::Move,
            Held::Handle(_) => Reason::Resize,
            Held::Draw(_) => Reason::Draw,
            Held::Image => Reason::Pan,
        };
        match press.draft {
            Some(draft) => propose(draft, press.from, reason),
            None => used(),
        }
    }

    fn cancel(&mut self) -> Reply {
        let Some(press) = self.press.take() else {
            return Reply::default();
        };
        self.look = press.look;
        Reply {
            say: press.draft.map(|_| "Cancelled.".to_owned()),
            ..used()
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers, crop: Crop) -> Reply {
        if !self.takes(key, modifiers) {
            return Reply::default();
        }
        if self.press.is_some() {
            return if key == Key::Escape {
                self.cancel()
            } else {
                used()
            };
        }
        match key {
            Key::Arrow(arrow) => self.nudge(arrow, modifiers, crop),
            Key::Home => self.reset(crop),
            Key::Space => {
                self.space = true;
                used()
            }
            Key::Char('0') => self.step(Zoom::Whole, crop),
            Key::Char('-' | '_') => self.step(Zoom::Out, crop),
            Key::Char(_) => self.step(Zoom::In, crop),
            Key::Escape => Reply::default(),
        }
    }

    fn nudge(&mut self, arrow: Arrow, modifiers: Modifiers, crop: Crop) -> Reply {
        // A pixel of a large photo is too small to see before zooming in.
        let point = self.view(crop).map_or(1.0, |view| view.transform().zoom);
        let step = (1.0 / point).round().max(1.0) * if modifiers.shift { LARGE } else { 1.0 };
        let by = match arrow {
            Arrow::Left => [-step, 0.0],
            Arrow::Right => [step, 0.0],
            Arrow::Up => [0.0, -step],
            Arrow::Down => [0.0, step],
        };
        let from = crop.rect();
        if modifiers.alt {
            let aspect = self.options.ratio();
            let handle = Handle::SouthEast;
            // At the edge of the image, the frame makes room on its other side.
            let rect = self.options.resize(from, handle, by, aspect, false);
            let next = self.options.whole(rect, handle, aspect);
            return propose(next, crop, Reason::Resize);
        }
        let next = (self.options).moved(crop, [from[0] + by[0], from[1] + by[1]]);
        propose(next, crop, Reason::Move)
    }

    fn reset(&mut self, crop: Crop) -> Reply {
        if self.press.is_some() {
            return used();
        }
        let zoomed = self.look.is_closer();
        self.look = WHOLE;
        self.series = None;
        let mut reply = propose(self.options.largest(), crop, Reason::Reset);
        if zoomed || reply.change.is_some() {
            reply.say = Some(format!("Reset. Crop {}.", self.options.largest()));
        }
        reply
    }

    fn step(&mut self, zoom: Zoom, crop: Crop) -> Reply {
        let now = self.look.zoom;
        let (to, speaks) = match zoom {
            Zoom::In => (now * 1.25, true),
            Zoom::Out => (now * 0.8, true),
            Zoom::Whole => (1.0, true),
            Zoom::To(to) => (to, false),
        };
        let mut reply = self.zoom_to(to, None, crop);
        reply.say = speaks.then(|| {
            let shown = reply.change.map_or(crop, |change| change.crop);
            let percent = (self.look.zoom * 100.0).round();
            format!("Zoom {percent}%. Crop {shown}.")
        });
        reply
    }

    fn pinch(&mut self, input: viewport::Input, at: Point, crop: Crop) -> Reply {
        let (Some(mut view), Some(base)) = (self.view(crop), self.base()) else {
            return Reply::default();
        };
        view.on(input);
        self.zoom_to(view.transform().zoom / base, Some(at), crop)
    }

    /// Zoom the image around a point while the frame stays where it is on
    /// screen. A frame at a limit follows the image instead.
    fn zoom_to(&mut self, to: f32, at: Option<Point>, crop: Crop) -> Reply {
        if self.press.is_some() || !to.is_finite() {
            return used();
        }
        let to = to.min(self.max_zoom()).max(1.0);
        if (to - self.look.zoom).abs() < 1e-5 {
            return used();
        }
        let series = self.series(at, crop);
        let (Some(view), Some(base)) = (self.project(series.look, None), self.base()) else {
            return used();
        };
        let size = self.options.size();
        let [x, y, w, h] = series.from;
        let middle = [x + w / 2.0, y + h / 2.0];
        let pin = at.map_or(middle, |at| self.spot(&view, at));
        let shrink = series.look.zoom / to;
        let wanted = [
            pin[0] + (x - pin[0]) * shrink,
            pin[1] + (y - pin[1]) * shrink,
            w * shrink,
            h * shrink,
        ];
        let aspect = Some(w / h);
        let exact = self.options.settle(wanted, aspect);
        let next = if (shrink - 1.0).abs() < 1e-5 {
            series.start
        } else {
            self.options.whole(exact, Handle::Move, aspect)
        };
        // The middle of the frame keeps its place on screen.
        let still = view.to_screen(middle);
        let [left, top, width, height] = self.surface;
        let screen = [left + width / 2.0, top + height / 2.0];
        let center = std::array::from_fn(|i| {
            let now = exact[i] + exact[i + 2] / 2.0;
            (now + (screen[i] - still[i]) / (base * to)) / size[i]
        });
        let look = Look { zoom: to, center };
        self.look = self
            .project(look, Some(next.rect()))
            .and_then(|view| self.look_of(&view))
            .unwrap_or(look);
        self.series = Some(Series {
            exact,
            last: next,
            ..series
        });
        Reply {
            change: changed(next, crop, Reason::Zoom),
            ..used()
        }
    }

    fn series(&self, at: Option<Point>, crop: Crop) -> Series {
        let last = self.series.filter(|series| series.last == crop);
        if let Some(series) = last.filter(|series| series.at == at) {
            return series;
        }
        let from = last.map_or_else(
            || {
                let [x, y, w, h] = crop.rect();
                // Zooming would otherwise magnify what rounding did to the ratio.
                let height = self.options.ratio().map_or(h, |ratio| w / ratio);
                [x, y + (h - height) / 2.0, w, height]
            },
            |series| series.exact,
        );
        Series {
            at,
            start: crop,
            from,
            look: self.look,
            exact: from,
            last: crop,
        }
    }

    /// The point of the image under a point on screen, or the nearest one.
    fn spot(&self, view: &Viewport, at: Point) -> Point {
        let size = self.options.size();
        let at = view.to_canvas(at);
        std::array::from_fn(|i| at[i].min(size[i]).max(0.0))
    }

    fn room(&self) -> Point {
        let padding = 2.0 * self.options.padding.max(0.0);
        [self.surface[2] - padding, self.surface[3] - padding]
    }

    /// Screen units for one pixel of the image when all of it shows.
    fn base(&self) -> Option<f32> {
        let (room, size) = (self.room(), self.options.size());
        let base = (room[0] / size[0]).min(room[1] / size[1]);
        (base.is_finite() && base > 0.0).then_some(base)
    }

    fn view(&self, crop: Crop) -> Option<Viewport> {
        // The view waits for a drag, which may leave it.
        let show = match self.held() {
            Some(_) => None,
            None => Some(self.options.fit(crop).rect()),
        };
        self.project(self.look, show)
    }

    /// Place the image. It covers the surface, or is in the middle where it is
    /// smaller. `show` is brought into view.
    fn project(&self, look: Look, show: Option<Rect>) -> Option<Viewport> {
        let base = self.base()?;
        let (room, size) = (self.room(), self.options.size());
        let padding = self.options.padding.max(0.0);
        let mut zoom = base * look.zoom.min(self.max_zoom()).max(1.0);
        if let Some([_, _, w, h]) = show {
            zoom = zoom.min(room[0] / w).min(room[1] / h).max(base);
        }
        let offset = std::array::from_fn(|i| {
            let middle = self.surface[i + 2] / 2.0;
            let length = size[i] * zoom;
            if length <= room[i] {
                middle - length / 2.0
            } else {
                (middle - look.center[i] * length)
                    .max(padding + room[i] - length)
                    .min(padding)
            }
        });
        let mut view = Viewport::new(self.surface);
        view.set_limits(base, base * self.max_zoom());
        view.on(viewport::Input::Set(Transform { offset, zoom }));
        if let Some(rect) = show {
            view.on(viewport::Input::Reveal(rect, Padding::all(padding)));
        }
        Some(view)
    }

    fn look_of(&self, view: &Viewport) -> Option<Look> {
        let base = self.base()?;
        let size = self.options.size();
        let Transform { offset, zoom } = view.transform();
        let center = std::array::from_fn(|i| {
            (self.surface[i + 2] / 2.0 - offset[i]) / (size[i] * zoom).max(f32::EPSILON)
        });
        Some(Look {
            zoom: zoom / base,
            center,
        })
    }
}

fn used() -> Reply {
    Reply {
        handled: true,
        ..Reply::default()
    }
}

fn changed(crop: Crop, from: Crop, reason: Reason) -> Option<Change> {
    (crop != from).then_some(Change { crop, reason })
}

fn propose(crop: Crop, from: Crop, reason: Reason) -> Reply {
    let change = changed(crop, from, reason);
    Reply {
        change,
        say: change.map(|change| format!("Crop {}.", change.crop)),
        ..used()
    }
}

fn place(view: &Viewport, [x, y, w, h]: Rect) -> Rect {
    let Transform { offset, zoom } = view.transform();
    [
        x * zoom + offset[0],
        y * zoom + offset[1],
        w * zoom,
        h * zoom,
    ]
}
