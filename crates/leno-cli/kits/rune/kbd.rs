// SPDX-License-Identifier: MIT-0

//! The keys of a shortcut.

use super::style::{Part, Theme, label, restyle};
use rune::{El, row};

/// One cap per key.
#[must_use]
pub struct Kbd<'a> {
    theme: Theme,
    keys: &'a [&'a str],
    label: Option<&'a str>,
    key_style: Option<Part<'a>>,
}

impl<'a> Kbd<'a> {
    pub fn new(theme: Theme, keys: &'a [&'a str]) -> Self {
        Self {
            theme,
            keys,
            label: None,
            key_style: None,
        }
    }

    /// Say the shortcut in words. The default reads the keys in order.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// Restyle every cap.
    pub fn style_key(mut self, style: Part<'a>) -> Self {
        self.key_style = Some(style);
        self
    }

    pub fn build(self) -> El {
        let m = self.theme.metrics.kbd;
        let t = &self.theme;
        let name = self
            .label
            .map_or_else(|| self.keys.join(" "), str::to_owned);
        row()
            .gap(m.gap)
            .center_y()
            .role("image")
            .label(name)
            .children(self.keys.iter().map(|key| {
                let cap = row()
                    .center()
                    .h(m.height)
                    .min_w(m.height)
                    .px(m.padding)
                    .radius(t.radii.sm)
                    .fill(t.soft)
                    .border(1.0, t.border)
                    .a11y_hidden()
                    .child(label(*key, m.font, t.muted));
                restyle(cap, self.key_style)
            }))
    }
}
