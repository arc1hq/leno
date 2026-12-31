// SPDX-License-Identifier: MIT-0

//! The shape of content that is still loading. Bands of skeletons that appear
//! together move in step.

use super::gauge::alternate;
use super::style::Theme;
use rune::{Easing, El, LoopSpec, col, el};

/// The share of the width that the last of several lines takes.
const LAST: f32 = 0.6;

#[derive(Clone, Copy)]
enum Shape {
    Text(usize),
    Block(f32),
    Circle(f32),
}

/// A placeholder that assistive technology skips. Mark the region that loads with `El::busy`.
#[must_use]
pub struct Skeleton {
    theme: Theme,
    shape: Shape,
}

impl Skeleton {
    /// Lines of text. The last of several is shorter.
    pub fn text(theme: Theme, lines: usize) -> Self {
        Self {
            theme,
            shape: Shape::Text(lines),
        }
    }

    /// A box that fills its container's width.
    pub fn block(theme: Theme, height: f32) -> Self {
        Self {
            theme,
            shape: Shape::Block(height),
        }
    }

    pub fn circle(theme: Theme, size: f32) -> Self {
        Self {
            theme,
            shape: Shape::Circle(size),
        }
    }

    pub fn build(self, key: &str) -> El {
        let m = self.theme.metrics.skeleton;
        let round = self.theme.radii.md;
        let shape = match self.shape {
            Shape::Text(lines) => col().w_full().gap(m.gap).children((0..lines).map(|line| {
                let share = if lines > 1 && line + 1 == lines {
                    LAST
                } else {
                    1.0
                };
                self.bone(round, share).h(m.line).w_frac(share)
            })),
            Shape::Block(height) => self.bone(round, 1.0).w_full().h(height),
            Shape::Circle(size) => self.bone(size / 2.0, 1.0).size(size, size),
        };
        shape.key(key).a11y_hidden()
    }

    /// One shape, which covers `share` of the width that its band crosses.
    fn bone(&self, radius: f32, share: f32) -> El {
        let m = self.theme.metrics.skeleton;
        let t = &self.theme;
        let bone = || el().w_full().h_full().radius(radius).fill(t.soft);
        let pulse =
            bone().looping(LoopSpec::opacity(f64::from(m.pulse), 0.0, m.dim, 1.0).essential(true));
        let scale = t.motion_scale();
        if scale == 0.0 {
            return el().child(pulse);
        }
        let clear = t.sheen.alpha(0.0);
        let sweep = LoopSpec::slide(f64::from(m.sweep * scale), [0.0, 0.0], [1.0, 0.0])
            .easing(Easing::LINEAR);
        // One band wider than the full line, so the band starts and ends out of sight.
        let band = el()
            .pin(Some(-m.band), Some(0.0), None, Some(0.0))
            .right_frac(1.0 - 1.0 / share)
            .looping(sweep)
            .child(el().w(m.band).h_full().linear_gradient(
                std::f32::consts::FRAC_PI_2,
                [(0.0, clear), (0.5, t.sheen), (1.0, clear)],
            ));
        el().children(alternate(
            bone().clip_corners([radius; 4]).child(band),
            pulse,
        ))
    }
}
