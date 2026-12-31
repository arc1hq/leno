// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::Span;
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
            .then_with(|| a.start.total_cmp(&b.start))
            .then_with(|| b.end.total_cmp(&a.end))
    });
    let mut result = BTreeMap::new();
    let mut remaining = ordered.as_slice();
    while let Some(first) = remaining.first() {
        let mut end = first.end;
        let mut lanes = Vec::new();
        let mut group = Vec::new();
        for &span in remaining {
            if !group.is_empty() && (span.track != first.track || span.start >= end) {
                break;
            }
            end = end.max(span.end);
            let lane = lanes
                .iter()
                .position(|to| *to <= span.start)
                .unwrap_or(lanes.len());
            if lane == lanes.len() {
                lanes.push(span.end);
            } else {
                lanes[lane] = span.end;
            }
            group.push((span.id.as_str(), lane));
        }
        remaining = &remaining[group.len()..];
        for (id, lane) in group {
            result.insert(
                id,
                Lane {
                    lane,
                    lanes: lanes.len(),
                },
            );
        }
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
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Keep {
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

    pub(super) fn raw(self, track: Track<'_>, point: Point) -> f64 {
        let axis = usize::from(self.axis == Axis::Vertical);
        let size = track.bounds[axis + 2];
        let mut t = if size > 0.0 {
            f64::from(point[axis] - track.bounds[axis]) / f64::from(size)
        } else {
            0.0
        };
        if self.rtl && axis == 0 {
            t = 1.0 - t;
        }
        self.min + t.clamp(0.0, 1.0) * (self.max - self.min)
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
            .clamp(self.min, self.max)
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
        let longest = self
            .max_size
            .unwrap_or(available)
            .max(shortest)
            .min(available);
        let size = (span.end - span.start).max(shortest).min(longest);
        match keep {
            Keep::Size | Keep::Start => {
                span.start = span.start.max(self.min).min(
                    self.max
                        - if matches!(keep, Keep::Size) {
                            size
                        } else {
                            shortest
                        },
                );
                span.end = (span.start + size).min(self.max);
            }
            Keep::End => {
                span.end = span.end.min(self.max).max(self.min + shortest);
                span.start = (span.end - size).max(self.min);
            }
        }
        span.start = self.clean(span.start).max(self.min);
        span.end = self.clean(span.end).min(self.max);
        span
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
