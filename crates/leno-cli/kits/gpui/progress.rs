// SPDX-License-Identifier: MIT-0

//! How far a task has come. Pass `None` while its length is unknown.

use std::{f32::consts::TAU, time::Duration};

use gpui::{
    Animation, AnimationExt, AnyElement, App, Div, ElementId, SharedString, Stateful, Window, div,
    prelude::*, relative,
};
use leno_gpui::gauge;
pub use leno_gpui::progress::{Progress as Range, Status};

use super::{clock::phase, gauge::Gauge, style::Theme};

/// A bar that fills its container's width.
#[must_use]
pub struct Progress {
    theme: Theme,
    name: SharedString,
    value: Range,
    label: bool,
    format: Option<Box<dyn Fn(f64) -> String>>,
}

impl Progress {
    /// Measure `value` from 0 to 100, or show an unknown amount for `None`.
    pub fn new(theme: Theme, name: impl Into<SharedString>, value: Option<f64>) -> Self {
        Self {
            theme,
            name: name.into(),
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
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// `id` carries the bar's motion from one render to the next.
    pub fn build(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let m = self.theme.metrics.progress;
        let gauge = Gauge {
            theme: &self.theme,
            part: "progress",
            track: m.track,
            gap: m.gap,
            fill: m.fill,
            fonts: (m.label, m.value),
        };
        let words = self.value.value_text(self.format.as_deref());
        let bar = match self.value.fraction() {
            Some(fraction) => gauge.fill(gauge.bar(), fraction),
            None => self.unknown(gauge.bar(), window, cx),
        };
        let root = gauge::progress(div().id(id), self.value, words.clone());
        gauge
            .column(root, self.name, words, self.label)
            .child(gauge.track().child(bar))
    }

    fn unknown(&self, bar: Div, window: &mut Window, cx: &mut App) -> AnyElement {
        let m = self.theme.metrics.progress;
        let sweep = m.sweep * self.theme.motion_scale();
        let period = Duration::try_from_secs_f32(sweep).unwrap_or_default();
        if period.is_zero() || cx.reduce_motion() {
            let phase = phase(m.pulse, window, cx);
            let bright = 0.5 + 0.5 * (phase * TAU).cos();
            let opacity = m.dim + (1. - m.dim) * bright;
            return bar.w_full().opacity(opacity).into_any_element();
        }
        bar.w(relative(m.bar))
            .with_animation(
                "sweep",
                Animation::new(period).repeat(),
                move |bar, phase| bar.left(relative(phase * (1. + m.bar) - m.bar)),
            )
            .into_any_element()
    }
}
