// SPDX-License-Identifier: MIT-0

//! A measurement within a known range, such as used storage. For work that
//! moves toward an end, use [`Progress`](super::progress::Progress).

use super::gauge::Gauge;
use super::style::{Part, Theme};
use leno_rune::meter::{self, Range};
use rune::{El, col};

/// A bar that fills its container's width.
#[must_use]
pub struct Meter<'a> {
    value: Range,
    label: bool,
    format: Option<&'a dyn Fn(f64) -> String>,
    gauge: Gauge<'a>,
}

impl<'a> Meter<'a> {
    /// Measure `value` from 0 to 100.
    pub fn new(theme: Theme, name: &'a str, value: f64) -> Self {
        Self {
            value: Range::new(Some(value)),
            label: false,
            format: None,
            gauge: Gauge {
                theme,
                name,
                sizes: theme.metrics.meter,
                track_style: None,
                bar_style: None,
            },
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

    /// Restyle the track. It clips the bar.
    pub fn style_track(mut self, style: Part<'a>) -> Self {
        self.gauge.track_style = Some(style);
        self
    }

    /// Restyle the bar, such as its color near a limit.
    pub fn style_bar(mut self, style: Part<'a>) -> Self {
        self.gauge.bar_style = Some(style);
        self
    }

    pub fn build(self) -> El {
        let words = self.value.value_text(self.format);
        let mut root = col()
            .w_full()
            .gap(self.gauge.sizes.gap)
            .label(self.gauge.name);
        if self.label {
            root = root.child(self.gauge.header(words.as_deref()));
        }
        let fraction = self.value.fraction().unwrap_or_default();
        meter::meter(root.child(self.gauge.filled(fraction)), self.value, words)
    }
}
