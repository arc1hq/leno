// SPDX-License-Identifier: MIT-0

//! The bar that a meter and a progress share.

use super::style::{Part, Theme, label, restyle, spring, text_style};
use super::theme::Meter;
use rune::{Cycle, El, LoopSpec, Shadow, Transition, el, row, text};

/// Reduced motion holds a loop at its still value. These two never change
/// otherwise, so the renderer alone chooses between the sweep and the pulse.
const MOVING: Cycle = Cycle {
    period: 1.0,
    phase: 0.0,
    stops: &[(1.0, 1.0)],
    still: 0.0,
    fps: 1.0,
};

const RESTING: Cycle = Cycle {
    stops: &[(1.0, 0.0)],
    still: 1.0,
    ..MOVING
};

pub(crate) fn whole() -> El {
    row()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::none())
}

/// Show `moving`, or `resting` while the renderer reduces motion.
pub(crate) fn alternate(moving: El, resting: El) -> Vec<El> {
    vec![
        whole()
            .key("sweep")
            .looping(LoopSpec::cycle(MOVING))
            .child(moving),
        whole()
            .key("pulse")
            .looping(LoopSpec::cycle(RESTING))
            .child(resting),
    ]
}

/// The named track that progress bars and meters share.
pub(crate) struct Gauge<'a> {
    pub theme: Theme,
    pub name: &'a str,
    pub sizes: Meter,
    pub track_style: Option<Part<'a>>,
    pub bar_style: Option<Part<'a>>,
}

impl Gauge<'_> {
    pub(crate) fn header(&self, words: Option<&str>) -> El {
        let m = self.sizes;
        let t = &self.theme;
        let value = text_style(m.value).features("'tnum' 1");
        row()
            .key("header")
            .w_full()
            .gap(m.gap)
            .a11y_hidden()
            .child(
                label(self.name, m.label, t.ink)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .children(words.map(|words| text(words.to_owned()).font(value).color(t.muted)))
    }

    pub(crate) fn filled(&self, fraction: f64) -> El {
        let spring = spring(self.sizes.fill, self.theme.motion_scale());
        let bar = self
            .bar()
            .key("fill")
            .w_frac(narrow(fraction))
            .motion(spring)
            .transition(Transition::none());
        self.track().child(restyle(bar, self.bar_style))
    }

    pub(crate) fn track(&self) -> El {
        let height = self.sizes.track;
        let track = row()
            .key("track")
            .w_full()
            .h(height)
            .radius(height / 2.0)
            .clip_corners([height / 2.0; 4])
            .fill(self.theme.well)
            .box_shadow(Shadow {
                y: 1.0,
                blur: 1.0,
                inset: true,
                color: self.theme.groove,
                ..Shadow::default()
            })
            .a11y_hidden();
        restyle(track, self.track_style)
    }

    pub(crate) fn bar(&self) -> El {
        el().h_full()
            .radius(self.sizes.track / 2.0)
            .fill(self.theme.accent)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a fraction of the track is within f32's range"
)]
fn narrow(fraction: f64) -> f32 {
    fraction as f32
}
