// SPDX-License-Identifier: MIT-0

//! A level within a range, such as storage in use. Use a progress bar for a
//! task that finishes.

use gpui::{App, Div, ElementId, SharedString, Stateful, StyleRefinement, Window, div, prelude::*};
use leno_gpui::gauge;
pub use leno_gpui::progress::Progress as Range;

use super::{
    gauge::Gauge,
    style::{Theme, restyle},
};

/// A bar that fills its container's width.
#[must_use]
pub struct Meter {
    theme: Theme,
    name: SharedString,
    value: f64,
    range: (f64, f64),
    label: bool,
    format: Option<Box<dyn Fn(f64) -> String>>,
    track_style: StyleRefinement,
    bar_style: StyleRefinement,
}

impl Meter {
    /// Measure `value` from 0 to 100. A value that is not a number is empty.
    pub fn new(theme: Theme, name: impl Into<SharedString>, value: f64) -> Self {
        Self {
            theme,
            name: name.into(),
            value,
            range: (0., 100.),
            label: false,
            format: None,
            track_style: StyleRefinement::default(),
            bar_style: StyleRefinement::default(),
        }
    }

    /// Measure the value from `min` to `max`.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.range = (min, max);
        self
    }

    /// Show the name and the value's text above the bar.
    pub fn label(mut self, label: bool) -> Self {
        self.label = label;
        self
    }

    /// Write the value in your own words. The default is a whole percentage.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Restyle the track.
    pub fn style_track(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.track_style = style(self.track_style);
        self
    }

    /// Restyle the filled part of the track.
    pub fn style_bar(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.bar_style = style(self.bar_style);
        self
    }

    /// `id` carries the bar's motion from one render to the next.
    pub fn build(self, id: impl Into<ElementId>, _: &mut Window, _: &mut App) -> Stateful<Div> {
        let m = self.theme.metrics.meter;
        let gauge = Gauge {
            theme: &self.theme,
            part: "meter",
            track: m.track,
            gap: m.gap,
            fill: m.fill,
            fonts: (m.label, m.value),
        };
        let (min, max) = self.range;
        let empty = Range::new(None).range(min, max).min();
        let value = if self.value.is_finite() {
            self.value
        } else {
            empty
        };
        let range = Range::new(Some(value)).range(min, max);
        let words = range.value_text(self.format.as_deref());
        let bar = restyle(gauge.bar(), &self.bar_style);
        let bar = gauge.fill(bar, range.fraction().unwrap_or_default());
        let root = gauge::meter(div().id(id), range, words.clone());
        gauge
            .column(root, self.name, words, self.label)
            .child(restyle(gauge.track(), &self.track_style).child(bar))
    }
}
