// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/rating.md")]

#[cfg(test)]
mod tests;

pub use super::slider::Key;
use super::slider::Steps;
use crate::{
    Point, Rect,
    behavior::{
        hover::safe::within,
        preview::{self, Effect, Preview},
    },
};

/// Scores closer than this are the same.
const SLACK: f32 = 1e-3;

/// The scores that one rating offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct Scale {
    stars: u16,
    half: bool,
    clearable: bool,
}

impl Scale {
    /// Whole stars, and no way back to no score.
    pub const fn new(stars: u16) -> Self {
        Self {
            stars,
            half: false,
            clearable: false,
        }
    }

    /// Offer half stars as well.
    pub const fn half(mut self, half: bool) -> Self {
        self.half = half;
        self
    }

    /// Let people remove their score.
    pub const fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub const fn stars(self) -> u16 {
        self.stars
    }

    pub const fn is_clearable(self) -> bool {
        self.clearable
    }

    /// The smallest score, and the distance between two scores.
    pub const fn step(self) -> f32 {
        if self.half { 0.5 } else { 1.0 }
    }

    pub fn max(self) -> f32 {
        self.stars.into()
    }

    fn steps(self) -> Steps {
        Steps::new(0.0, self.max(), self.step()).large_step(1.0)
    }

    fn parts(self) -> u16 {
        self.stars.saturating_mul(if self.half { 2 } else { 1 })
    }

    fn score(self, part: u16) -> f32 {
        f32::from(part) * self.step()
    }

    /// Each score and the part of the row that picks it.
    fn boxes(self, row: Row) -> Vec<(u16, Rect)> {
        let [x, y, width, height] = row.bounds;
        let parts = self.parts();
        let each = width / f32::from(parts.max(1));
        (1..=parts)
            .map(|part| {
                let from_start = f32::from(if row.rtl { parts - part } else { part - 1 });
                (part, [x + from_start * each, y, each, height])
            })
            .collect()
    }
}

/// Where the stars are. They share the width evenly, with no gaps, so put any
/// space inside each star's own part. `bounds` and every point use the same
/// coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub bounds: Rect,
    /// Whether the first star is at the right.
    pub rtl: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// The pointer is over the stars with nothing held.
    Hover {
        at: Point,
        row: Row,
    },
    Leave,
    Down {
        at: Point,
        row: Row,
    },
    Move(Point),
    Up(Point),
    Cancel,
    Key(Key),
    /// An exact score, such as one from assistive technology.
    Set(f32),
    Clear,
}

/// The score a person wants. `None` removes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub score: Option<f32>,
}

/// What the pointer previews. The host keeps the score.
#[derive(Clone, Debug, PartialEq)]
pub struct Rating {
    scale: Scale,
    preview: Preview<u16>,
    /// The part just pressed. It previews again once the pointer has left it,
    /// so a cleared score stays visibly clear.
    spent: Option<u16>,
}

impl Rating {
    pub fn new(scale: Scale) -> Self {
        Self {
            scale,
            preview: Preview::default(),
            spent: None,
        }
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// Replace the scale. A different one ends a press and drops the preview.
    pub fn set_scale(&mut self, scale: Scale) {
        if self.scale != scale {
            *self = Self::new(scale);
        }
    }

    pub fn previewing(&self) -> Option<f32> {
        self.preview.current().map(|part| self.scale.score(*part))
    }

    pub fn dragging(&self) -> bool {
        self.preview.dragging()
    }

    /// The score to draw: the preview, or else the saved one. 0 is no score.
    pub fn shown(&self, value: Option<f32>) -> f32 {
        let score = self
            .previewing()
            .or(value.filter(|value| value.is_finite()));
        score.unwrap_or(0.0).clamp(0.0, self.scale.max())
    }

    /// Returns a score other than `value`, for the host to save or ignore.
    pub fn on(&mut self, input: Input, value: Option<f32>) -> Option<Change> {
        let value = value.filter(|value| value.is_finite());
        match input {
            Input::Hover { at, row } => {
                if !self.dragging() {
                    let boxes = self.scale.boxes(row);
                    let over = under(&boxes, at);
                    if over != self.spent {
                        self.spent = None;
                    }
                    self.look(preview::Input::Hover(over.filter(|_| self.spent.is_none())));
                }
                None
            }
            Input::Leave => {
                if !self.dragging() {
                    self.spent = None;
                    self.look(preview::Input::Hover(None));
                }
                None
            }
            Input::Down { at, row } => {
                let boxes = self.scale.boxes(row);
                if let Some(key) = under(&boxes, at) {
                    self.look(preview::Input::Down { key, boxes });
                }
                None
            }
            Input::Move(at) => {
                self.look(preview::Input::Move(at));
                None
            }
            Input::Up(at) => {
                let part = self.look(preview::Input::Up(at))?;
                self.spent = Some(part);
                let score = self.scale.score(part);
                if same(Some(score), value) {
                    return self.propose(None, value);
                }
                self.propose(Some(score), value)
            }
            Input::Cancel => {
                self.look(preview::Input::Cancel);
                None
            }
            Input::Key(_) | Input::Set(_) | Input::Clear if self.dragging() => None,
            Input::Key(key) => {
                self.uncover();
                let moved = self.scale.steps().key(&[value.unwrap_or(0.0)], 0, key)?;
                self.settle(moved.first().copied()?, value)
            }
            Input::Set(score) => {
                self.uncover();
                let score = Some(score).filter(|score| score.is_finite())?;
                self.settle(self.scale.steps().snap(score), value)
            }
            Input::Clear => {
                self.uncover();
                self.propose(None, value)
            }
        }
    }

    /// Show the saved score again while the pointer rests on a star, which would
    /// otherwise hide what a key changes.
    fn uncover(&mut self) {
        if let Some(part) = self.preview.current().copied() {
            self.spent = Some(part);
            self.look(preview::Input::Hover(None));
        }
    }

    /// Returns the chosen part.
    fn look(&mut self, input: preview::Input<u16>) -> Option<u16> {
        self.preview
            .on(input, None, |_| true)
            .into_iter()
            .find_map(|effect| match effect {
                Effect::Choose(part) => Some(part),
                Effect::Preview(..) | Effect::Announce(_) => None,
            })
    }

    /// Below the first score is no score, where that is allowed.
    fn settle(&self, score: f32, value: Option<f32>) -> Option<Change> {
        let score = if score >= self.scale.step() {
            Some(score)
        } else if self.scale.clearable {
            None
        } else {
            Some(self.scale.step())
        };
        self.propose(score, value)
    }

    fn propose(&self, score: Option<f32>, value: Option<f32>) -> Option<Change> {
        let allowed = score.is_some() || self.scale.clearable;
        (allowed && self.scale.stars > 0 && !same(score, value)).then_some(Change { score })
    }
}

fn under(boxes: &[(u16, Rect)], at: Point) -> Option<u16> {
    let found = boxes.iter().find(|(_, bounds)| within(*bounds, at));
    found.map(|(part, _)| *part)
}

fn same(a: Option<f32>, b: Option<f32>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < SLACK,
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// How much of one star a score covers, from 0 to 1. `at` counts from 0.
pub fn fill(shown: f32, at: u16) -> f32 {
    (shown - f32::from(at)).clamp(0.0, 1.0)
}

/// A score in English, such as “3.7 of 5 stars”. It keeps one decimal.
pub fn value_text(score: Option<f32>, stars: u16) -> String {
    let Some(score) = score.filter(|score| score.is_finite()) else {
        return "No rating".into();
    };
    let score = (score * 10.0).round() / 10.0;
    let noun = if stars == 1 { "star" } else { "stars" };
    format!("{score} of {stars} {noun}")
}
