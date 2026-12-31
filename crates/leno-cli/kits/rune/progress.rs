// SPDX-License-Identifier: MIT-0

//! How far a task has come. Pass `None` while its length is unknown.

use super::gauge::{Gauge, alternate, whole};
use super::style::Theme;
use super::theme::Meter;
use rune::{Easing, El, LoopSpec, col};

pub use leno_rune::progress::{Progress as Range, Status};

/// A bar that fills its container's width.
#[must_use]
pub struct Progress<'a> {
    theme: Theme,
    name: &'a str,
    value: Range,
    label: bool,
    format: Option<&'a dyn Fn(f64) -> String>,
}

impl<'a> Progress<'a> {
    /// Measure `value` from 0 to 100, or show an unknown amount for `None`.
    pub fn new(theme: Theme, name: &'a str, value: Option<f64>) -> Self {
        Self {
            theme,
            name,
            value: Range::new(value),
            label: false,
            format: None,
        }
    }

    /// Measure the value from `min` to `max`.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.value = self.value.range(min, max);
        self
    }

    /// Show the name and the value's text above the bar.
    pub fn label(mut self, label: bool) -> Self {
        self.label = label;
        self
    }

    /// Write the value in your own words. The default is a whole percentage.
    pub fn format(mut self, format: &'a dyn Fn(f64) -> String) -> Self {
        self.format = Some(format);
        self
    }

    pub fn build(self) -> El {
        let gauge = self.gauge();
        let words = self.value.value_text(self.format);
        let (min, max) = (self.value.min(), self.value.max());
        let mut root = col()
            .w_full()
            .gap(gauge.sizes.gap)
            .role("progressbar")
            .label(self.name)
            .range_value(
                self.value.value().unwrap_or(f64::NAN),
                min.min(max),
                max.max(min),
            );
        if let Some(words) = &words {
            root = root.a11y_value(words.clone());
        }
        if self.label {
            root = root.child(gauge.header(words.as_deref()));
        }
        root.child(match self.value.fraction() {
            Some(fraction) => gauge.filled(fraction),
            None => gauge.track().children(self.unknown()),
        })
    }

    fn gauge(&self) -> Gauge<'a> {
        let m = self.theme.metrics.progress;
        Gauge {
            theme: self.theme,
            name: self.name,
            sizes: Meter {
                track: m.track,
                gap: m.gap,
                fill: m.fill,
                label: m.label,
                value: m.value,
            },
            track_style: None,
            bar_style: None,
        }
    }

    fn unknown(&self) -> Vec<El> {
        let m = self.theme.metrics.progress;
        let scale = self.theme.motion_scale();
        let bar = || self.gauge().bar();
        let pulse =
            |period: f32| LoopSpec::opacity(f64::from(period), 0.0, m.dim, 1.0).essential(true);
        if scale == 0.0 {
            return vec![whole().child(bar().w_full().looping(pulse(m.pulse)))];
        }
        let sweep = LoopSpec::slide(f64::from(m.sweep * scale), [-1.0, 0.0], [1.0 / m.bar, 0.0])
            .easing(Easing::LINEAR);
        alternate(
            bar().w_frac(m.bar).looping(sweep),
            bar().w_full().looping(pulse(m.pulse)),
        )
    }
}
