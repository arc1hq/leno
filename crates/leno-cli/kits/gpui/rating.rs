// SPDX-License-Identifier: MIT-0

//! Stars that show a score and let people pick one. The app keeps the score.

use std::rc::Rc;

use gpui::{App, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px};
pub use leno_gpui::rating::{Scale, value_text};
use leno_gpui::{gauge, progress::Progress, rating};

use super::{
    icons,
    style::{Theme, halo, restyle},
    theme::{DISABLED, Density},
};

type OnPreview = Rc<dyn Fn(&Option<f32>, &mut Window, &mut App)>;
type Words = Box<dyn Fn(Option<f32>) -> String>;

/// A row of stars, five unless you pass another scale.
#[must_use]
pub struct Rating {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    scale: Scale,
    rtl: bool,
    disabled: bool,
    words: Option<Words>,
    on_preview: Option<OnPreview>,
    star_style: StyleRefinement,
}

impl Rating {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            scale: Scale::new(5),
            rtl: false,
            disabled: false,
            words: None,
            on_preview: None,
            star_style: StyleRefinement::default(),
        }
    }

    /// Change the number of stars, offer halves, or let people remove their score.
    pub fn scale(mut self, scale: Scale) -> Self {
        self.scale = scale;
        self
    }

    /// Put the first star at the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Say each score in your own words. The default is “3 of 5 stars”.
    pub fn value_text(mut self, words: impl Fn(Option<f32>) -> String + 'static) -> Self {
        self.words = Some(Box::new(words));
        self
    }

    /// Hear which score the pointer previews, such as to name it beside the stars.
    /// `None` means that they show the saved score again.
    pub fn on_preview(
        mut self,
        on_preview: impl Fn(&Option<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_preview = Some(Rc::new(on_preview));
        self
    }

    /// Restyle the filled part of every star, such as its text color.
    pub fn style_star(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.star_style = style(self.star_style);
        self
    }

    /// Let people pick a score. `on_change` receives the new one, or `None` once
    /// it is removed.
    pub fn build(
        self,
        value: Option<f32>,
        on_change: impl Fn(&Option<f32>, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let id = self.key.clone();
        let bound = rating::bind(id, self.scale, value, self.rtl, self.disabled, window, cx);
        let bound = match self.on_preview.clone() {
            Some(hear) => bound.on_preview(move |score, window, cx| hear(score, window, cx)),
            None => bound,
        };
        let row = self
            .row(bound.shown())
            .when(self.disabled, |el| el.opacity(DISABLED))
            .when(bound.is_focus_visible(window), |el| {
                el.child(halo(&self.theme, self.theme.radii.sm))
            });
        bound.control(row, self.words(value), on_change)
    }

    /// Only show a score, such as an average of 3.7. It takes no focus.
    pub fn display(self, value: f32) -> Stateful<Div> {
        let most = self.scale.max();
        let value = if value.is_finite() { value } else { 0. };
        let value = value.clamp(0., most);
        let range = Progress::new(Some(value.into())).range(0., most.into());
        gauge::meter(self.row(value), range, Some(self.words(Some(value))))
    }

    fn words(&self, value: Option<f32>) -> String {
        match &self.words {
            Some(words) => words(value),
            None => value_text(value, self.scale.stars()),
        }
    }

    fn row(&self, shown: f32) -> Stateful<Div> {
        let key = self.key.clone();
        div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .aria_label(self.name.clone())
            .relative()
            .flex()
            .flex_none()
            .self_start()
            .when(self.rtl, Styled::flex_row_reverse)
            .children((0..self.scale.stars()).map(|at| self.star(at, rating::fill(shown, at))))
    }

    fn star(&self, at: u16, fill: f32) -> Div {
        let m = self.theme.sizes().stars;
        let key = format!("{}-fill-{at}", self.key);
        let rest_key = format!("{}-rest-{at}", self.key);
        // Each part shows its own share of the star. An outline below the filled
        // part would show through it while the rating is disabled.
        let part = |share: f32, right: bool| {
            let part = div().absolute().top_0().h_full().overflow_hidden();
            let part = part.w(px(m.size * share));
            if right { part.right_0() } else { part.left_0() }
        };
        let inside = |right: bool| {
            let glyph = div().absolute().top_0();
            if right {
                glyph.right_0()
            } else {
                glyph.left_0()
            }
        };
        let filled = part(fill, self.rtl)
            .debug_selector(move || key)
            .text_color(self.theme.accent);
        let filled = restyle(filled, &self.star_style)
            .child(inside(self.rtl).child(icons::STAR_FILL.solid(m.size)));
        let edge = icons::STAR.draw(m.size, self.theme.choice_edge);
        let rest = part(1. - fill, !self.rtl)
            .debug_selector(move || rest_key)
            .child(inside(!self.rtl).child(edge));
        let star = div().relative().size(px(m.size)).child(rest).child(filled);
        div().flex_none().px(px(m.gap / 2.)).child(star)
    }
}
