// SPDX-License-Identifier: MIT-0

//! The bar that a meter and a progress share.

use gpui::{
    AnimationExt, AnyElement, BoxShadow, Div, SharedString, Stateful, div, prelude::*, px, relative,
};

use super::{
    clock::narrow,
    style::{Theme, spring, typography},
    theme::{Spring, Text},
};

pub(crate) struct Gauge<'a> {
    pub theme: &'a Theme,
    pub part: &'static str,
    pub track: f32,
    pub gap: f32,
    pub fill: Spring,
    /// The label's and the value's.
    pub fonts: (Text, Text),
}

impl Gauge<'_> {
    /// Lay out the root, with the name and the value's text above the track if `label` is set.
    pub(crate) fn column(
        &self,
        root: Stateful<Div>,
        name: SharedString,
        words: Option<String>,
        label: bool,
    ) -> Stateful<Div> {
        let t = self.theme;
        let header = label.then(|| {
            let name = typography(div(), self.fonts.0)
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(t.ink)
                .child(name.clone());
            div()
                .flex()
                .gap(px(self.gap))
                .child(name)
                .when_some(words, |el, words| {
                    let value = typography(div(), self.fonts.1).flex_none();
                    el.child(value.text_color(t.muted).child(words))
                })
        });
        root.aria_label(name)
            .flex()
            .flex_col()
            .w_full()
            .gap(px(self.gap))
            .children(header)
    }

    pub(crate) fn track(&self) -> Div {
        let part = self.part;
        div()
            .debug_selector(move || format!("{part}-track"))
            .relative()
            .w_full()
            .h(px(self.track))
            .rounded_full()
            .overflow_hidden()
            .bg(self.theme.well)
            .shadow(vec![
                BoxShadow::new(px(0.), px(1.), self.theme.groove)
                    .blur_radius(px(1.))
                    .inset(),
            ])
    }

    pub(crate) fn bar(&self) -> Div {
        let part = self.part;
        div()
            .debug_selector(move || format!("{part}-bar"))
            .absolute()
            .h_full()
            .rounded_full()
            .bg(self.theme.accent)
    }

    /// Ease the bar to a fraction of the track.
    pub(crate) fn fill(&self, bar: Div, fraction: f64) -> AnyElement {
        let motion = spring(self.theme, self.fill, narrow(fraction)).with_epsilon(0.001);
        bar.left_0()
            .with_spring("fill", motion, |bar, fraction| bar.w(relative(fraction)))
            .into_any_element()
    }
}
