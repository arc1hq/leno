// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/viewport.md")]

#[cfg(test)]
mod tests;

use super::roving::Arrow;
use crate::{Point, Rect, behavior::drag};

/// How far an arrow key pans, in screen units.
pub const PAN_STEP: f32 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub offset: Point,
    pub zoom: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            offset: [0.0; 2],
            zoom: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Padding {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Padding {
    pub const fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub padding: Padding,
    pub max_zoom: f32,
}

impl Default for Fit {
    fn default() -> Self {
        Self {
            padding: Padding::all(32.0),
            max_zoom: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Pixel,
    Line,
    Page,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Wheel,
    Drag,
    Pinch,
    ZoomKey,
    PanKey,
    Focus,
    Find,
    Imperative,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub transform: Transform,
    pub reason: Reason,
}

impl Change {
    pub fn announce_percent(self) -> Option<f32> {
        (self.reason == Reason::ZoomKey).then(|| (100.0 * self.transform.zoom).round())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Set(Transform),
    Pan(Point),
    ZoomTo {
        zoom: f32,
        at: Option<Point>,
    },
    ZoomBy {
        factor: f32,
        at: Option<Point>,
    },
    Fit(Rect, Fit),
    Reveal(Rect, Padding),
    Scroll {
        delta: Point,
        focus: bool,
    },
    Wheel {
        delta: Point,
        unit: Unit,
        zoom: bool,
        at: Point,
    },
    /// One step of a pinch that the system recognized, such as on a trackpad.
    Magnify {
        factor: f32,
        at: Point,
    },
    Key {
        key: char,
        at: Option<Point>,
    },
    /// Show what lies in a direction. `page` goes most of the surface at once.
    Arrow {
        arrow: Arrow,
        page: bool,
    },
    Down {
        id: u64,
        at: Point,
        middle: bool,
        over_item: bool,
    },
    Move {
        id: u64,
        at: Point,
    },
    Up(u64),
    Cancel(u64),
    Space {
        held: bool,
        claimed: bool,
    },
    Blur,
}

impl Input {
    pub fn reveal(rect: Rect) -> Self {
        Self::Reveal(rect, Padding::all(24.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Pass,
    Handled,
    Capture(u64),
    Release { id: u64, suppress_click: bool },
    Changed(Change),
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Gesture {
    center: Point,
    distance: f32,
    initial: Transform,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Viewport {
    surface: Rect,
    min_zoom: f32,
    max_zoom: f32,
    transform: Transform,
    pointers: Vec<(u64, Point)>,
    gesture: Gesture,
    dragged: bool,
    space: bool,
}

impl Viewport {
    pub fn new(surface: Rect) -> Self {
        Self {
            surface,
            min_zoom: 0.1,
            max_zoom: 4.0,
            transform: Transform::default(),
            pointers: Vec::new(),
            gesture: Gesture::default(),
            dragged: false,
            space: false,
        }
    }

    pub fn set_limits(&mut self, min: f32, max: f32) -> bool {
        if !min.is_finite() || !max.is_finite() || min <= 0.0 || max < min {
            return false;
        }
        if [min, max].map(f32::to_bits) == [self.min_zoom, self.max_zoom].map(f32::to_bits) {
            return true;
        }
        self.min_zoom = min;
        self.max_zoom = max;
        self.transform.zoom = self.transform.zoom.clamp(min, max);
        self.rebase();
        true
    }

    pub fn set_surface(&mut self, surface: Rect) {
        if self.surface.map(f32::to_bits) != surface.map(f32::to_bits) {
            self.surface = surface;
            self.rebase();
        }
    }

    pub fn transform(&self) -> Transform {
        self.transform
    }

    pub fn panning(&self) -> bool {
        self.dragged || self.space
    }

    pub fn surface(&self) -> Rect {
        self.surface
    }

    /// Whether a pointer holds the view, even before it moved.
    pub fn held(&self) -> bool {
        !self.pointers.is_empty()
    }

    pub fn to_canvas(&self, point: Point) -> Point {
        let Transform { offset, zoom } = self.transform;
        std::array::from_fn(|i| (point[i] - self.surface[i] - offset[i]) / zoom)
    }

    pub fn to_screen(&self, point: Point) -> Point {
        let Transform { offset, zoom } = self.transform;
        std::array::from_fn(|i| point[i] * zoom + self.surface[i] + offset[i])
    }

    pub fn rect_of(&self, [left, top, width, height]: Rect) -> Rect {
        let [x, y] = self.to_canvas([left, top]);
        [
            x,
            y,
            width / self.transform.zoom,
            height / self.transform.zoom,
        ]
    }

    pub fn visible(&self) -> Rect {
        self.rect_of(self.surface)
    }

    pub fn on(&mut self, input: Input) -> Effect {
        self.on_if(input, |_| true)
    }

    pub fn on_if(&mut self, input: Input, accept: impl FnOnce(Change) -> bool) -> Effect {
        let tracked = matches!(input, Input::Move { .. });
        let (mut transform, reason) = match input {
            Input::Down {
                id,
                at,
                middle,
                over_item,
            } => return self.down(id, at, middle, over_item),
            Input::Up(id) | Input::Cancel(id) => return self.release(id),
            Input::Move { id, at } => {
                let Some(next) = self.moved(id, at) else {
                    return Effect::Pass;
                };
                next
            }
            Input::Space { held, claimed } => {
                if held && claimed {
                    return Effect::Pass;
                }
                self.space = held;
                return Effect::Handled;
            }
            Input::Blur => {
                self.space = false;
                self.pointers.clear();
                self.dragged = false;
                return Effect::Handled;
            }
            Input::Set(view) => (view, Reason::Imperative),
            Input::Pan(delta) => (self.pan(delta), Reason::Imperative),
            Input::ZoomTo { zoom, at } => (self.zoom(zoom, at), Reason::Imperative),
            Input::ZoomBy { factor, at } => (
                self.zoom(self.transform.zoom * factor, at),
                Reason::Imperative,
            ),
            Input::Fit(rect, options) => (self.fit(rect, options), Reason::Imperative),
            Input::Reveal(rect, pad) => (self.reveal(rect, pad), Reason::Focus),
            Input::Scroll { delta, focus } => (
                self.pan(delta.map(|v| -v)),
                if focus { Reason::Focus } else { Reason::Find },
            ),
            Input::Wheel {
                delta,
                unit,
                zoom,
                at,
            } => (self.wheel(delta, unit, zoom, at), Reason::Wheel),
            Input::Magnify { factor, at } => (
                self.zoom(self.transform.zoom * factor, Some(at)),
                Reason::Pinch,
            ),
            Input::Arrow { arrow, page } => {
                let by = |axis: usize| {
                    if page {
                        (self.surface[axis + 2] * 0.9).max(PAN_STEP)
                    } else {
                        PAN_STEP
                    }
                };
                let delta = match arrow {
                    Arrow::Left => [by(0), 0.0],
                    Arrow::Right => [-by(0), 0.0],
                    Arrow::Up => [0.0, by(1)],
                    Arrow::Down => [0.0, -by(1)],
                };
                (self.pan(delta), Reason::PanKey)
            }
            Input::Key { key, at } => {
                let zoom = match key {
                    '+' | '=' => self.transform.zoom * 1.25,
                    '-' | '_' => self.transform.zoom * 0.8,
                    '0' => 1.0,
                    _ => return Effect::Pass,
                };
                (self.zoom(zoom, at), Reason::ZoomKey)
            }
        };
        transform.zoom = transform.zoom.clamp(self.min_zoom, self.max_zoom);
        if transform == self.transform
            || !transform.zoom.is_finite()
            || !transform.offset.into_iter().all(f32::is_finite)
        {
            return Effect::Handled;
        }
        let change = Change { transform, reason };
        if !accept(change) {
            return Effect::Handled;
        }
        self.transform = transform;
        if !tracked {
            self.rebase();
        }
        Effect::Changed(change)
    }

    fn wheel(&self, delta: Point, unit: Unit, zoom: bool, at: Point) -> Transform {
        let amount = match unit {
            Unit::Pixel => 1.0,
            Unit::Line => 16.0,
            Unit::Page => self.surface[3],
        };
        if zoom {
            let exponent = -0.01 * (delta[1] * amount).clamp(-50.0, 50.0);
            self.zoom(self.transform.zoom * exponent.exp(), Some(at))
        } else {
            self.pan(delta.map(|v| -v * amount))
        }
    }

    fn pan(&self, delta: Point) -> Transform {
        Transform {
            offset: std::array::from_fn(|i| self.transform.offset[i] + delta[i]),
            ..self.transform
        }
    }

    fn zoom(&self, zoom: f32, at: Option<Point>) -> Transform {
        let zoom = zoom.clamp(self.min_zoom, self.max_zoom);
        if zoom.to_bits() == self.transform.zoom.to_bits() {
            return self.transform;
        }
        let offset = std::array::from_fn(|i| {
            let pivot = at.map_or(self.surface[i + 2] / 2.0, |p| p[i] - self.surface[i]);
            pivot - (pivot - self.transform.offset[i]) * (zoom / self.transform.zoom)
        });
        Transform { offset, zoom }
    }

    fn fit(&self, rect: Rect, options: Fit) -> Transform {
        let pad = options.padding;
        let room = [
            self.surface[2] - pad.left - pad.right,
            self.surface[3] - pad.top - pad.bottom,
        ];
        let size = [rect[2].max(1.0), rect[3].max(1.0)];
        let zoom = options
            .max_zoom
            .min(room[0] / size[0])
            .min(room[1] / size[1])
            .clamp(self.min_zoom, self.max_zoom);
        let offset = std::array::from_fn(|i| {
            [pad.left, pad.top][i] + room[i] / 2.0 - (rect[i] + size[i] / 2.0) * zoom
        });
        Transform { offset, zoom }
    }

    fn reveal(&self, rect: Rect, pad: Padding) -> Transform {
        let delta = std::array::from_fn(|i| {
            let start = rect[i] * self.transform.zoom + self.transform.offset[i];
            let end = start + rect[i + 2] * self.transform.zoom;
            let low = [pad.left, pad.top][i];
            let high = self.surface[i + 2] - [pad.right, pad.bottom][i];
            if end - start > high - low {
                (low + high - start - end) / 2.0
            } else if start < low {
                low - start
            } else {
                (high - end).min(0.0)
            }
        });
        self.pan(delta)
    }

    fn down(&mut self, id: u64, at: Point, middle: bool, over_item: bool) -> Effect {
        if (over_item && !middle && !self.space) || self.pointers.iter().any(|p| p.0 == id) {
            return Effect::Pass;
        }
        self.pointers.push((id, at));
        self.rebase();
        Effect::Capture(id)
    }

    fn release(&mut self, id: u64) -> Effect {
        let Some(index) = self.pointers.iter().position(|p| p.0 == id) else {
            return Effect::Pass;
        };
        self.pointers.remove(index);
        self.rebase();
        let suppress_click = self.pointers.is_empty() && std::mem::take(&mut self.dragged);
        Effect::Release { id, suppress_click }
    }

    fn measure(&self) -> (Point, f32) {
        let mut center = [0.0; 2];
        let mut count = 0.0;
        for &(_, point) in &self.pointers {
            count += 1.0;
            for i in 0..2 {
                center[i] += (point[i] - center[i]) / count;
            }
        }
        let distance = match self.pointers.as_slice() {
            [(_, a), (_, b), ..] => (a[0] - b[0]).hypot(a[1] - b[1]),
            _ => 0.0,
        };
        (center, distance)
    }

    fn rebase(&mut self) {
        let (center, distance) = self.measure();
        self.gesture = Gesture {
            center,
            distance,
            initial: self.transform,
        };
    }

    fn moved(&mut self, id: u64, at: Point) -> Option<(Transform, Reason)> {
        self.pointers.iter_mut().find(|p| p.0 == id)?.1 = at;
        let (center, distance) = self.measure();
        let Gesture {
            center: start,
            distance: span,
            initial,
        } = self.gesture;
        self.dragged |= self.pointers.len() > 1 || drag::threshold(start, center, drag::THRESHOLD);
        if span > 0.0 {
            let zoom = (initial.zoom * distance / span).clamp(self.min_zoom, self.max_zoom);
            let offset = std::array::from_fn(|i| {
                let anchor = (start[i] - self.surface[i] - initial.offset[i]) / initial.zoom;
                center[i] - self.surface[i] - anchor * zoom
            });
            Some((Transform { offset, zoom }, Reason::Pinch))
        } else {
            let offset = std::array::from_fn(|i| initial.offset[i] + (center[i] - start[i]));
            Some((Transform { offset, ..initial }, Reason::Drag))
        }
    }
}
