// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! The crop under a ratio and limits, in whole pixels of the image.

use std::fmt;

use crate::{
    Point, Rect,
    behavior::resize::{self, Handle},
};

/// A part of an image, in the image's own pixels from its top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// What people hear, such as "300 by 200 at 40, 30".
impl fmt::Display for Crop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            x,
            y,
            width,
            height,
        } = self;
        write!(f, "{width} by {height} at {x}, {y}")
    }
}

impl Crop {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub(super) fn rect(self) -> Rect {
        [self.x, self.y, self.width, self.height].map(float)
    }
}

/// The image, and what a crop of it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// The width and height of the image in its own pixels. Nothing shows or
    /// works while one of them is zero.
    pub image: [u32; 2],
    /// The width of the crop over its height, such as `16. / 9.`. Without one,
    /// people choose the shape.
    pub aspect: Option<f32>,
    /// The smallest width and height of the crop, in pixels of the image.
    pub min: [u32; 2],
    /// The largest width and height. It wins over the smallest.
    pub max: [u32; 2],
    /// How far the image zooms in, where 1 shows all of it.
    pub max_zoom: f32,
    /// Let people draw a new frame beside the current one. Without this, such a
    /// drag moves the image.
    pub draw: bool,
    /// Room around the image, in screen units, for handles on its edge.
    pub padding: f32,
    /// How far from an edge of the frame a press still takes it, in screen
    /// units. Touch doubles it.
    pub reach: f32,
    pub disabled: bool,
}

impl Options {
    pub const fn new(image: [u32; 2]) -> Self {
        Self {
            image,
            aspect: None,
            min: [1; 2],
            max: [u32::MAX; 2],
            max_zoom: 10.0,
            draw: false,
            padding: 12.0,
            reach: 8.0,
            disabled: false,
        }
    }

    /// The largest crop, in the middle of the image. Start with it.
    pub fn largest(&self) -> Crop {
        let aspect = self.ratio();
        let (_, [w, h]) = self.sizes(aspect);
        let [width, height] = self.size();
        let rect = [(width - w) / 2.0, (height - h) / 2.0, w, h];
        self.whole(rect, Handle::Move, aspect)
    }

    /// The nearest crop that is allowed. Call it when the ratio or a limit
    /// changes. A crop that is allowed stays as it is.
    pub fn fit(&self, crop: Crop) -> Crop {
        let aspect = self.ratio();
        let from = crop.rect();
        let rect = self.settle(from, aspect);
        if rect.map(f32::to_bits) == from.map(f32::to_bits) {
            return crop;
        }
        if [rect[2], rect[3]].map(f32::to_bits) == [from[2], from[3]].map(f32::to_bits) {
            return self.moved(crop, [rect[0], rect[1]]);
        }
        self.whole(rect, Handle::Move, aspect)
    }

    pub(super) fn size(&self) -> Point {
        self.image.map(float)
    }

    pub(super) fn ratio(&self) -> Option<f32> {
        self.aspect.filter(|n| n.is_finite() && *n > 0.0)
    }

    /// The smallest and the largest size, at a ratio if there is one.
    pub(super) fn sizes(&self, aspect: Option<f32>) -> (Point, Point) {
        let image = self.size();
        let most: Point = std::array::from_fn(|i| image[i].min(float(self.max[i].max(1))));
        let least: Point = std::array::from_fn(|i| float(self.min[i].max(1)).min(most[i]));
        let Some(ratio) = aspect else {
            return (least, most);
        };
        let most = most[0].min(most[1] * ratio);
        let least = least[0].max(least[1] * ratio).min(most);
        ([least, least / ratio], [most, most / ratio])
    }

    /// Bring a box to an allowed size around its middle, and into the image.
    pub(super) fn settle(&self, [x, y, w, h]: Rect, aspect: Option<f32>) -> Rect {
        let (least, most) = self.sizes(aspect);
        let image = self.size();
        let between = |i: usize, n: f32| n.max(least[i]).min(most[i]);
        let [width, height] = match aspect {
            None => [between(0, w), between(1, h)],
            Some(ratio) => {
                // Whole pixels are off the ratio by less than one.
                let near = (w / ratio - h).abs().min((h * ratio - w).abs()) <= 1.0;
                let wanted = if near { w } else { (w * h * ratio).sqrt() };
                let width = between(0, wanted);
                if near && (width - w).abs() < 0.01 {
                    [w, h.min(image[1])]
                } else {
                    [width, width / ratio]
                }
            }
        };
        let place = |from: f32, old: f32, new: f32, room: f32| {
            (from + (old - new) / 2.0).min(room - new).max(0.0)
        };
        [
            place(x, w, width, image[0]),
            place(y, h, height, image[1]),
            width,
            height,
        ]
    }

    /// Move a box's edges by pixels of the image.
    pub(super) fn resize(
        &self,
        from: Rect,
        handle: Handle,
        by: Point,
        aspect: Option<f32>,
        bound: bool,
    ) -> Rect {
        let (min, max) = self.sizes(aspect);
        let [w, h] = self.size();
        let limits = resize::Limits {
            bounds: bound.then_some([0.0, 0.0, w, h]),
            min,
            max,
            aspect,
        };
        self.settle(resize::resize_box(from, handle, by, limits), aspect)
    }

    /// Round a box to whole pixels. The edges that `handle` does not move stay
    /// where they are.
    pub(super) fn whole(&self, [x, y, w, h]: Rect, handle: Handle, aspect: Option<f32>) -> Crop {
        // The longer side is rounded first, so that the other is off the ratio
        // by half a pixel at most.
        let [w_, h_] = match aspect {
            None => [w.round(), h.round()],
            Some(ratio) if ratio >= 1.0 => [w.round(), (w.round() / ratio).round()],
            Some(ratio) => [(h.round() * ratio).round(), h.round()],
        };
        let image = self.size();
        let size = [w_.max(1.0).min(image[0]), h_.max(1.0).min(image[1])];
        let held = handle.point([0.0, 0.0, 1.0, 1.0]).map(|n| 1.0 - n);
        let place = |from: f32, old: f32, i: usize| {
            let still = from + old * held[i];
            (still - size[i] * held[i])
                .round()
                .min(image[i] - size[i])
                .max(0.0)
        };
        let [x, y] = [place(x, w, 0), place(y, h, 1)];
        let [x, y, width, height] = [x, y, size[0], size[1]].map(pixels);
        Crop::new(x, y, width, height)
    }

    /// The same size elsewhere in the image.
    pub(super) fn moved(&self, crop: Crop, to: Point) -> Crop {
        let image = self.size();
        let [_, _, w, h] = crop.rect();
        let place = |i: usize, size: f32| pixels(to[i].round().min(image[i] - size).max(0.0));
        Crop {
            x: place(0, w),
            y: place(1, h),
            ..crop
        }
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 16 million pixels a side"
)]
fn float(n: u32) -> f32 {
    n as f32
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded and inside the image already"
)]
fn pixels(n: f32) -> u32 {
    n as u32
}
