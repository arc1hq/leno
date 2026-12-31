// SPDX-License-Identifier: MIT-0

//! Work of unknown length in a small space.

use super::icons;
use super::style::Theme;
use super::theme::SPINNER_PERIOD;
use rune::{Color, El, LoopSpec, icon, row};

/// How much longer a turn takes in a view without motion.
const CALM: f32 = 3.0;

/// A turning arc. It keeps turning under reduced motion, because a still one looks stuck.
#[must_use]
pub struct Spinner<'a> {
    theme: Theme,
    size: f32,
    color: Color,
    label: Option<&'a str>,
}

impl<'a> Spinner<'a> {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            size: theme.metrics.spinner,
            color: theme.muted,
            label: None,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Announce the work. Without a label, assistive technology skips the spinner.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn build(self, key: &str) -> El {
        let scale = match self.theme.motion_scale() {
            0.0 => CALM,
            scale => scale,
        };
        let turn = LoopSpec::rotation(f64::from(SPINNER_PERIOD * scale))
            .fps(30.0)
            .essential(true);
        let arc = arc(key, self.size, self.color, 0.0).key(key).looping(turn);
        match self.label {
            Some(label) => arc.role("status").label(label),
            None => arc.a11y_hidden(),
        }
    }
}

/// The arc over the content it replaces, such as the label of a busy button.
pub(crate) fn spinner(key: &str, size: f32, ink: Color, scale: f32) -> El {
    row()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .a11y_hidden()
        .child(arc(key, size, ink, scale))
}

pub(crate) fn arc(key: &str, size: f32, ink: Color, scale: f32) -> El {
    let mut arc = icon(&icons::SPINNER, size)
        .key(format!("{key}-spinner"))
        .color(ink);
    if scale > 0.0 {
        arc = arc.looping(LoopSpec::rotation(f64::from(SPINNER_PERIOD * scale)).fps(30.0));
    }
    arc
}
