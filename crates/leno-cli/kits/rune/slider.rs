// SPDX-License-Identifier: MIT-0

//! A track with one or more thumbs. Store a [`Model`] in app state and pass
//! every [`Event`] to `Model::on`, which returns true once a change is committed.

use super::style::{Part, Theme, restyle};
use super::theme::{DISABLED, FOCUS};
use leno_rune::slider::{control, thumb};
use rune::{Direction, El, Orientation, Shadow, Spring, Tx, col, el, row};

pub use leno_rune::slider::{Event, Slider as Model, Step, Steps};

/// Appearance and names for one slider. It fills its container's width, or its
/// height when the model is vertical.
#[must_use]
pub struct Slider<'a> {
    theme: Theme,
    name: &'a str,
    thumbs: &'a [&'a str],
    text: Option<&'a dyn Fn(f32) -> String>,
    track_style: Option<Part<'a>>,
    range_style: Option<Part<'a>>,
    thumb_style: Option<Part<'a>>,
}

impl<'a> Slider<'a> {
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            thumbs: &[],
            text: None,
            track_style: None,
            range_style: None,
            thumb_style: None,
        }
    }

    /// Name each thumb of a range, in value order. Thumbs without a name use the slider's.
    pub fn thumbs(mut self, names: &'a [&'a str]) -> Self {
        self.thumbs = names;
        self
    }

    /// Announce each value as text, such as a price or a duration.
    pub fn value_text(mut self, text: &'a dyn Fn(f32) -> String) -> Self {
        self.text = Some(text);
        self
    }

    /// Restyle the track. Its `clip_corners` cut the filled part.
    pub fn style_track(mut self, style: Part<'a>) -> Self {
        self.track_style = Some(style);
        self
    }

    /// Restyle the filled part of the track.
    pub fn style_range(mut self, style: Part<'a>) -> Self {
        self.range_style = Some(style);
        self
    }

    /// Restyle every thumb. Set its size in the theme, which also places it.
    pub fn style_thumb(mut self, style: Part<'a>) -> Self {
        self.thumb_style = Some(style);
        self
    }

    /// Draw the model's current values. Its `inset` is set for you.
    pub fn build<S: 'static>(
        self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.slider;
        let mut slider = model.clone();
        slider.inset = m.inset();
        let vertical = slider.orientation == Orientation::Vertical;
        let base = if vertical {
            row().w(m.thumb).h_full()
        } else {
            row().w_full().h(m.thumb)
        };
        // The model mirrors the thumbs already.
        let mut track = base
            .dir(Direction::Ltr)
            .label(self.name)
            .child(self.track(&slider));
        for at in 0..slider.values.len() {
            let fraction = slider.fraction(at).unwrap_or_default();
            track = track.child(
                line(vertical)
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .child(el().grow(fraction))
                    .child(self.thumb(&slider, at, send.clone()))
                    .child(el().grow(1.0 - fraction))
                    .instant_changes(),
            );
        }
        if slider.disabled {
            track = track.opacity(DISABLED);
        }
        control(track, &slider, send)
    }

    fn track(&self, slider: &Model) -> El {
        let sizes = self.theme.metrics.slider;
        let vertical = slider.orientation == Orientation::Vertical;
        let edge = Some((sizes.thumb - sizes.track) / 2.0);
        let (x, y) = if vertical {
            (edge, Some(0.0))
        } else {
            (Some(0.0), edge)
        };
        let ends = |at| slider.fraction(at).unwrap_or_default();
        let last = slider.values.len().saturating_sub(1);
        let (a, b) = (ends(0), ends(last));
        let reversed = vertical || slider.rtl;
        // Each end of a single-thumb range keeps the inset its thumb's center has.
        let parts = if last > 0 {
            let (low, high) = (a.min(b), a.max(b));
            [
                (sizes.inset(), low),
                (0.0, high - low),
                (sizes.inset(), 1.0 - high),
            ]
        } else if reversed {
            [(sizes.inset(), a), (sizes.inset(), 1.0 - a), (0.0, 0.0)]
        } else {
            [(0.0, 0.0), (sizes.inset(), a), (sizes.inset(), 1.0 - a)]
        };
        let fills = [None, Some(self.theme.accent), None];
        let track = line(vertical)
            .key(format!("{}-track", slider.thumb_key(0)))
            .pin(x, y, x, y)
            .radius(sizes.track / 2.0)
            .fill(self.theme.well)
            .box_shadow(Shadow {
                y: 1.0,
                blur: 1.0,
                inset: true,
                color: self.theme.groove,
                ..Shadow::default()
            })
            .clip_corners([sizes.track / 2.0; 4])
            .a11y_hidden()
            .instant_changes();
        restyle(track, self.track_style).children(parts.into_iter().zip(fills).map(
            |((basis, grow), fill)| {
                let part = el().flex_basis(basis).grow(grow).self_stretch();
                match fill {
                    Some(fill) => restyle(part.fill(fill), self.range_style),
                    None => part,
                }
            },
        ))
    }

    fn thumb<S: 'static>(
        &self,
        slider: &Model,
        at: usize,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.slider;
        let t = &self.theme;
        let key = slider.thumb_key(at);
        let mut face = el()
            .key(format!("{key}-face"))
            .size(m.thumb, m.thumb)
            .radius(m.thumb / 2.0)
            .fill(t.thumb)
            .gradient(t.thumb_shade.alpha(0.0), t.thumb_shade)
            .border(1.0, t.thumb_edge)
            .box_shadow(Shadow {
                spread: 0.5,
                color: t.thumb_ring,
                ..Shadow::default()
            })
            .shadow(1.0, 1.0, t.thumb_shadow)
            .focus_ring_for(key, FOCUS.width, FOCUS.offset, t.focus);
        if slider.active() == Some(at) {
            face = face.focus_ring_always();
        } else if !slider.disabled && !slider.read_only {
            face = face.group_border(t.thumb_edge_hover);
        }
        let size = m.thumb + 2.0 * m.reach;
        let mut hit = row()
            .size(size, size)
            .mx(-m.reach)
            .my(-m.reach)
            .center()
            .no_focus_ring()
            .hover_group_pointer()
            .label(self.thumbs.get(at).copied().unwrap_or(self.name))
            .child(restyle(face, self.thumb_style));
        if let (Some(text), Some(&value)) = (self.text, slider.values.get(at)) {
            hit = hit.a11y_value(text(value));
        }
        thumb(hit, slider, at, send).motion(Spring::NONE)
    }
}

fn line(vertical: bool) -> El {
    if vertical { col() } else { row() }
}
