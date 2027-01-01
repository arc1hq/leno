// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Edge, Span};
use crate::{Point, Rect};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lane {
    pub lane: usize,
    pub lanes: usize,
}

pub fn stack_spans(spans: &[Span]) -> BTreeMap<&str, Lane> {
    let mut ordered: Vec<_> = spans.iter().collect();
    ordered.sort_by(|a, b| {
        a.track
            .cmp(&b.track)
            .then_with(|| order((a.start, a.end), (b.start, b.end)))
    });
    let mut result = BTreeMap::new();
    for track in ordered.chunk_by(|a, b| a.track == b.track) {
        let ends: Vec<_> = track.iter().map(|span| (span.start, span.end)).collect();
        let ids = track.iter().map(|span| span.id.as_str());
        result.extend(ids.zip(stack(&ends)));
    }
    result
}

fn order(a: (f64, f64), b: (f64, f64)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then_with(|| b.1.total_cmp(&a.1))
}

/// Lanes for intervals in order of their start.
fn stack(mut remaining: &[(f64, f64)]) -> Vec<Lane> {
    let mut result = Vec::new();
    while let Some(&(_, mut end)) = remaining.first() {
        let mut ends = Vec::new();
        let first = result.len();
        for &(from, to) in remaining {
            if result.len() > first && from >= end {
                break;
            }
            end = end.max(to);
            let lane = ends
                .iter()
                .position(|end| *end <= from)
                .unwrap_or(ends.len());
            if lane == ends.len() {
                ends.push(to);
            } else {
                ends[lane] = to;
            }
            result.push(Lane { lane, lanes: 0 });
        }
        for lane in &mut result[first..] {
            lane.lanes = ends.len();
        }
        remaining = &remaining[result.len() - first..];
    }
    result
}

pub fn is_span_free(spans: &[Span], span: &Span) -> bool {
    spans.iter().all(|other| {
        other.id == span.id
            || other.track != span.track
            || other.end <= span.start
            || other.start >= span.end
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    #[default]
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track<'a> {
    pub id: &'a str,
    pub bounds: Rect,
}

/// One drawn piece of a span. A span that runs over the end of a part goes on
/// in the next one, so it can have several.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub span: Span,
    /// The place of this piece among the pieces of its span.
    pub index: usize,
    /// The part of a track it lies in, counted over all tracks.
    pub strip: usize,
    /// In the units of [`Track::bounds`].
    pub rect: Rect,
    /// Whether the span starts here, rather than in an earlier part or before the range.
    pub starts: bool,
    pub ends: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub min_size: Option<f64>,
    pub max_size: Option<f64>,
    pub click_size: Option<f64>,
    pub axis: Axis,
    pub rtl: bool,
    pub overlap: bool,
    /// Cut every track into this many equal parts that lie side by side across
    /// the axis. A week is one track of seven days, folded into columns.
    pub fold: u16,
    /// Let a span start before `min` or end after `max`, as one that runs into
    /// the next week does. At least one step of it stays in the range.
    pub overhang: bool,
    /// Divide every part into at least this many lanes, so that all pieces are
    /// as wide. Zero lets pieces that overlap nothing fill their part.
    pub lanes: u16,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            min_size: None,
            max_size: None,
            click_size: None,
            axis: Axis::Vertical,
            rtl: false,
            overlap: true,
            fold: 1,
            overhang: false,
            lanes: 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Keep {
    /// Move the span and leave its length alone.
    Whole,
    /// Move the span and bring its length within the limits.
    Size,
    Start,
    End,
}

impl Options {
    pub(super) fn valid(self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.step.is_finite()
            && self.step > 0.0
            && self.max - self.min >= self.step
            && (self.max - self.min).is_finite()
    }

    pub(super) fn allowed(self, spans: &[Span], target: &Span) -> bool {
        target.start.is_finite()
            && target.end.is_finite()
            && target.end > target.start
            && (self.overlap || is_span_free(spans, target))
    }

    /// The length of one part of a track.
    pub fn part(self) -> f64 {
        (self.max - self.min) / f64::from(self.fold.max(1))
    }

    /// Where a part lies. Columns read from the right when `rtl` is set.
    fn strip(self, track: Track<'_>, part: u16) -> Rect {
        let fold = self.fold.max(1);
        let cross = usize::from(self.axis == Axis::Horizontal);
        let part = if self.rtl && cross == 0 {
            fold - 1 - part.min(fold - 1)
        } else {
            part
        };
        let mut bounds = track.bounds;
        bounds[cross + 2] /= f32::from(fold);
        bounds[cross] += bounds[cross + 2] * f32::from(part);
        bounds
    }

    pub(super) fn raw(self, track: Track<'_>, point: Point) -> f64 {
        let axis = usize::from(self.axis == Axis::Vertical);
        let cross = 1 - axis;
        let far = |part: u16| {
            let bounds = self.strip(track, part);
            let delta = point[cross] - bounds[cross];
            (-delta).max(delta - bounds[cross + 2]).max(0.0)
        };
        let part = (1..self.fold).fold(
            0,
            |best, part| {
                if far(part) < far(best) { part } else { best }
            },
        );
        let bounds = self.strip(track, part);
        let size = bounds[axis + 2];
        let mut t = if size > 0.0 {
            f64::from(point[axis] - bounds[axis]) / f64::from(size)
        } else {
            0.0
        };
        if self.rtl && axis == 0 {
            t = 1.0 - t;
        }
        self.min + (f64::from(part) + t.clamp(0.0, 1.0)) * self.part()
    }

    pub fn value_at(self, track: Track<'_>, point: Point) -> f64 {
        self.snap(self.raw(track, point), f64::round)
    }

    pub fn track_at<'a>(self, tracks: &[Track<'a>], point: Point) -> Option<Track<'a>> {
        let cross = usize::from(self.axis == Axis::Horizontal);
        let distance = |track: &Track<'_>| {
            let delta = point[cross] - track.bounds[cross];
            (-delta).max(delta - track.bounds[cross + 2]).max(0.0)
        };
        tracks
            .iter()
            .copied()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    pub(super) fn snap(self, value: f64, round: fn(f64) -> f64) -> f64 {
        self.grid(value, round).clamp(self.min, self.max)
    }

    /// The nearest step, which can lie outside the range.
    pub(super) fn grid(self, value: f64, round: fn(f64) -> f64) -> f64 {
        if !self.valid() {
            return self.min;
        }
        let steps = (value - self.min) / self.step;
        let noise = 4.0 * f64::EPSILON * (value.abs() + self.min.abs() + self.step) / self.step;
        let half = (steps * 2.0).round() * 0.5;
        let steps = round(if (steps - half).abs() <= noise {
            half
        } else {
            steps
        });
        self.clean(self.step.mul_add(steps, self.min))
    }

    fn clean(self, value: f64) -> f64 {
        let mut scale = 1.0;
        for _ in 0..=15 {
            let rounded = |n: f64| (n * scale).round() / scale;
            if rounded(self.min).to_bits() == self.min.to_bits()
                && rounded(self.step).to_bits() == self.step.to_bits()
            {
                let near = rounded(value);
                let tolerance = 4.0 * f64::EPSILON * (value.abs() + self.min.abs() + self.step);
                if (near - value).abs() <= tolerance {
                    return near;
                }
                break;
            }
            scale *= 10.0;
        }
        value
    }

    pub(super) fn fit(self, mut span: Span, keep: Keep) -> Span {
        let available = self.max - self.min;
        let shortest = self
            .min_size
            .unwrap_or(self.step)
            .max(self.step)
            .min(available);
        let most = if self.overhang {
            f64::INFINITY
        } else {
            available
        };
        let longest = self.max_size.unwrap_or(most).max(shortest).min(most);
        let length = span.end - span.start;
        let size = match keep {
            Keep::Whole => length.min(most),
            Keep::Size | Keep::Start | Keep::End => length.max(shortest).min(longest),
        };
        // At least this much of a span that hangs over stays in the range.
        let inside = self.step.min(shortest);
        let (min, max) = if self.overhang {
            (f64::NEG_INFINITY, f64::INFINITY)
        } else {
            (self.min, self.max)
        };
        match keep {
            Keep::Whole | Keep::Size => {
                let inside = inside.min(size);
                let (first, last) = if self.overhang {
                    (self.min - size + inside, self.max - inside)
                } else {
                    (self.min, self.max - size)
                };
                span.start = span.start.min(last).max(first);
                span.end = span.start + size;
            }
            Keep::Start if self.overhang => {
                let least = self.min + inside - span.start;
                span.end = span.start + size.max(least);
            }
            Keep::End if self.overhang => {
                let least = span.end - self.max + inside;
                span.start = span.end - size.max(least);
            }
            Keep::Start => {
                span.start = span.start.max(min).min(max - shortest);
                span.end = (span.start + size).min(max);
            }
            Keep::End => {
                span.end = span.end.min(max).max(min + shortest);
                span.start = (span.end - size).max(min);
            }
        }
        span.start = self.clean(span.start).max(min);
        span.end = self.clean(span.end).min(max);
        span
    }

    /// Cut the spans at the ends of the parts and place the pieces, side by
    /// side where they overlap. They come in the order of their track and
    /// start. `least` is the shortest length a piece is drawn at, in units.
    pub fn pieces(self, tracks: &[Track<'_>], spans: &[Span], least: f64) -> Vec<Piece> {
        let length = self.part();
        let mut pieces = Vec::new();
        if !self.valid() {
            return pieces;
        }
        for track in tracks {
            let offset = pieces.len();
            let mut drawn = Vec::new();
            let mut spans: Vec<_> = spans.iter().filter(|s| s.track == track.id).collect();
            spans.sort_by(|a, b| order((a.start, a.end), (b.start, b.end)));
            for span in spans {
                let mut index = 0;
                for part in 0..self.fold.max(1) {
                    let min = length.mul_add(f64::from(part), self.min);
                    let max = min + length;
                    let (from, to) = (span.start.max(min), span.end.min(max));
                    if to < from || (to <= from && span.end > span.start) || from >= max {
                        continue;
                    }
                    let size = (to - from).max(least).min(length);
                    let from = from.min(max - size);
                    drawn.push((part, from, from + size));
                    pieces.push(Piece {
                        span: span.clone(),
                        index,
                        strip: 0,
                        rect: [0.0; 4],
                        starts: span.start >= min,
                        ends: span.end <= max,
                    });
                    index += 1;
                }
            }
            for part in 0..self.fold.max(1) {
                let mut here: Vec<_> = (0..drawn.len()).filter(|&at| drawn[at].0 == part).collect();
                let ends = |at: usize| (drawn[at].1, drawn[at].2);
                here.sort_by(|&a, &b| order(ends(a), ends(b)));
                let lanes = stack(&here.iter().map(|&at| ends(at)).collect::<Vec<_>>());
                let min = length.mul_add(f64::from(part), self.min);
                let inside = Self {
                    min,
                    max: min + length,
                    fold: 1,
                    ..self
                };
                for (at, mut lane) in here.into_iter().zip(lanes) {
                    lane.lanes = lane.lanes.max(usize::from(self.lanes));
                    let (from, to) = ends(at);
                    let piece = &mut pieces[offset + at];
                    let place = inside.layout(&Span::new("", "", from, to), Some(lane));
                    piece.rect = within(self.strip(*track, part), place);
                    piece.strip = usize::from(part);
                }
            }
        }
        let fold = usize::from(self.fold.max(1));
        for piece in &mut pieces {
            let track = tracks.iter().position(|t| t.id == piece.span.track);
            piece.strip += track.unwrap_or_default() * fold;
        }
        pieces
    }

    /// The topmost piece under a point, and the end of its span that a press
    /// within `reach` of it would resize. The middle half always moves the span.
    pub fn hit(self, pieces: &[Piece], at: Point, reach: f32) -> Option<(usize, Option<Edge>)> {
        let over = |piece: &Piece| {
            let [x, y, w, h] = piece.rect;
            (x..x + w).contains(&at[0]) && (y..y + h).contains(&at[1])
        };
        let found = pieces.iter().rposition(over)?;
        let piece = &pieces[found];
        let axis = usize::from(self.axis == Axis::Vertical);
        let size = piece.rect[axis + 2];
        let reach = reach.min(size / 4.0);
        let from = at[axis] - piece.rect[axis];
        let (to_start, to_end) = if self.rtl && axis == 0 {
            (size - from, from)
        } else {
            (from, size - from)
        };
        let edge = if piece.starts && to_start < reach {
            Some(Edge::Start)
        } else if piece.ends && to_end < reach {
            Some(Edge::End)
        } else {
            None
        };
        Some((found, edge))
    }

    pub fn layout(self, span: &Span, lane: Option<Lane>) -> [f64; 4] {
        let range = if self.max > self.min {
            self.max - self.min
        } else {
            1.0
        };
        let size = (span.end - span.start) / range;
        let from = (span.start - self.min) / range;
        let lane = lane.unwrap_or(Lane { lane: 0, lanes: 1 });
        let lanes = u32::try_from(lane.lanes).unwrap_or(u32::MAX).max(1);
        let index = u32::try_from(lane.lane).unwrap_or(u32::MAX).min(lanes - 1);
        let across = f64::from(index) / f64::from(lanes);
        let width = 1.0 / f64::from(lanes);
        let mut rect = match self.axis {
            Axis::Vertical => [across, from, width, size],
            Axis::Horizontal => [from, across, size, width],
        };
        if self.rtl {
            rect[0] = 1.0 - rect[0] - rect[2];
        }
        rect
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on screen fits in f32"
)]
fn within([x, y, w, h]: Rect, place: [f64; 4]) -> Rect {
    let [left, top, width, height] = place.map(|part| part as f32);
    [w.mul_add(left, x), h.mul_add(top, y), w * width, h * height]
}
