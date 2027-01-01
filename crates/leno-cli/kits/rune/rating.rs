// SPDX-License-Identifier: MIT-0

//! Stars that show a score and let people pick one. Store a [`Model`] in app
//! state, and the score next to it. Pass every [`Input`] to `Model::on`, and
//! save the score it returns.

use super::icons;
use super::style::{Part, Theme, restyle};
use super::theme::{DISABLED, Density, FOCUS};
use leno_rune::meter::{self, Range};
use leno_rune::rating::{control, fill};
use rune::{El, Tx, el, icon, row};

pub use leno_rune::rating::{Change, Input, Rating as Model, Scale, value_text};

/// A row of stars.
#[must_use]
pub struct Rating<'a> {
    theme: Theme,
    name: &'a str,
    words: Option<&'a dyn Fn(Option<f32>) -> String>,
    star_style: Option<Part<'a>>,
}

impl<'a> Rating<'a> {
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            words: None,
            star_style: None,
        }
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Say each score in your own words. The default is “3 of 5 stars”.
    pub fn value_text(mut self, words: &'a dyn Fn(Option<f32>) -> String) -> Self {
        self.words = Some(words);
        self
    }

    /// Restyle the filled part of every star, such as its color.
    pub fn style_star(mut self, style: Part<'a>) -> Self {
        self.star_style = Some(style);
        self
    }

    /// Let people pick a score.
    pub fn build<S: 'static>(
        self,
        model: &Model,
        value: Option<f32>,
        send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
    ) -> El {
        let stars = model.scale().stars();
        let base = self
            .row(model.key(), stars, model.shown(value))
            .radius(self.theme.radii.sm)
            .focus_ring(FOCUS.width, FOCUS.offset, self.theme.focus);
        let base = if model.disabled {
            base.opacity(DISABLED)
        } else {
            base
        };
        control(base, model, value, self.words(value, stars), send)
    }

    /// Only show a score, such as an average of 3.7. It takes no focus.
    pub fn display(self, key: &str, value: f32, stars: u16) -> El {
        let most = f32::from(stars);
        let value = if value.is_finite() { value } else { 0.0 };
        let value = value.clamp(0.0, most);
        let range = Range::new(Some(value.into())).range(0.0, most.into());
        let words = self.words(Some(value), stars);
        meter::meter(self.row(key, stars, value).key(key), range, Some(words))
    }

    fn words(&self, value: Option<f32>, stars: u16) -> String {
        match self.words {
            Some(words) => words(value),
            None => value_text(value, stars),
        }
    }

    fn row(&self, key: &str, stars: u16, shown: f32) -> El {
        row()
            .self_start()
            .label(self.name)
            .children((0..stars).map(|at| self.star(key, at, fill(shown, at))))
            .instant_changes()
    }

    fn star(&self, key: &str, at: u16, fill: f32) -> El {
        let m = self.theme.sizes().stars;
        let filled = icon(&icons::STAR_FILL, m.size).color(self.theme.accent);
        let clip = row()
            .key(format!("{key}-fill-{at}"))
            .size(m.size * fill, m.size)
            .clip_x()
            .child(restyle(filled, self.star_style));
        let star = el()
            .size(m.size, m.size)
            .child(icon(&icons::STAR, m.size).color(self.theme.choice_edge))
            .child(
                row()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .child(clip),
            );
        row().px(m.gap / 2.0).child(star).a11y_hidden()
    }
}
