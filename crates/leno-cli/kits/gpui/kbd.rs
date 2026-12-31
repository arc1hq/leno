// SPDX-License-Identifier: MIT-0

//! The keys of a shortcut.

use std::panic::Location;

use gpui::{Div, ElementId, Role, SharedString, Stateful, StyleRefinement, div, prelude::*, px};

use super::style::{Theme, restyle, typography};

/// One cap per key.
#[must_use]
pub struct Kbd {
    theme: Theme,
    keys: Vec<SharedString>,
    label: Option<SharedString>,
    key_style: StyleRefinement,
}

impl Kbd {
    pub fn new(theme: Theme, keys: &[&str]) -> Self {
        Self {
            theme,
            keys: keys.iter().map(|&key| key.to_owned().into()).collect(),
            label: None,
            key_style: StyleRefinement::default(),
        }
    }

    /// The accessible name, such as “Command K” for symbols. The default joins the keys.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Restyle every key.
    pub fn style_key(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.key_style = style(self.key_style);
        self
    }

    /// The ID comes from the name and this call's place in the source. Chain
    /// `id` if one shortcut repeats inside one parent.
    #[track_caller]
    pub fn build(self) -> Stateful<Div> {
        let m = self.theme.metrics.kbd;
        let t = &self.theme;
        let caller = ElementId::CodeLocation(*Location::caller());
        let name = self.label.unwrap_or_else(|| self.keys.join(" ").into());
        let keys = self.keys.into_iter().enumerate().map(|(at, key)| {
            // The edge is part of the height and of the padding.
            let cap = typography(div(), m.font)
                .debug_selector(move || format!("key-{at}"))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(m.height))
                .min_w(px(m.height))
                .px(px(m.padding - 1.))
                .rounded(px(t.radii.sm))
                .border_1()
                .border_color(t.border)
                .bg(t.soft)
                .text_color(t.muted)
                .whitespace_nowrap();
            restyle(cap, &self.key_style).child(key)
        });
        div()
            .id((caller, name.clone()))
            .role(Role::Label)
            .aria_label(name.clone())
            .aria_value(name)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(m.gap))
            .children(keys)
    }
}
