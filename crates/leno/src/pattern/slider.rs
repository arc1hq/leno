// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

const STEP_RANGE: i32 = 10_000;
const SLACK: f32 = 1e-3;
const LARGE: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    min: f32,
    max: f32,
    step: f32,
    large: Option<f32>,
    gap: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepButtons {
    pub fewer: bool,
    pub more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    values: [f32; 2],
    held: Option<[f32; 2]>,
}

impl Range {
    pub fn new(values: [f32; 2]) -> Range {
        Range { values, held: None }
    }

    pub fn values(self) -> [f32; 2] {
        self.values
    }

    #[must_use]
    pub fn grabbed(self) -> Range {
        Range {
            held: Some(self.values),
            ..self
        }
    }

    #[must_use]
    pub fn to(self, values: [f32; 2]) -> Range {
        Range { values, ..self }
    }

    #[must_use]
    pub fn cancelled(self) -> Range {
        Range {
            values: self.held.unwrap_or(self.values),
            held: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Less,
    More,
    LessLarge,
    MoreLarge,
    Home,
    End,
}

impl Steps {
    pub const fn new(min: f32, max: f32, step: f32) -> Steps {
        Steps {
            min,
            max,
            step,
            large: None,
            gap: 0,
        }
    }

    #[must_use]
    pub const fn large_step(mut self, large: f32) -> Steps {
        self.large = Some(large);
        self
    }

    #[must_use]
    pub const fn min_steps_between(mut self, steps: u16) -> Steps {
        self.gap = steps;
        self
    }

    pub fn step(self) -> f32 {
        if self.step.is_finite() && self.step > 0.0 {
            self.step
        } else {
            0.0
        }
    }

    pub fn increment(self) -> f32 {
        if self.step() > 0.0 { self.step } else { 1.0 }
    }

    fn large(self) -> f32 {
        self.large
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(self.increment() * LARGE)
    }

    fn gap(self) -> f32 {
        self.step() * f32::from(self.gap)
    }

    fn bounds(self) -> (f32, f32) {
        if self.valid() {
            (self.min.min(self.max), self.max.max(self.min))
        } else {
            (0.0, 0.0)
        }
    }

    pub fn valid(self) -> bool {
        (self.max - self.min).is_finite()
    }

    pub fn first(self) -> f32 {
        self.bounds().0
    }

    pub fn last(self) -> f32 {
        self.snap(self.bounds().1)
    }

    pub fn clamp(self, value: f32) -> f32 {
        let (lo, hi) = self.bounds();
        if value.is_finite() {
            value.clamp(lo, hi)
        } else {
            lo
        }
    }

    pub fn snap(self, value: f32) -> f32 {
        let (lo, hi) = self.bounds();
        let v = self.clamp(value);
        if self.step() <= 0.0 {
            return v;
        }
        let n = ((v - lo) / self.step).round();
        let snapped = lo + n * self.step;
        let snapped = if snapped > hi + self.step * SLACK {
            lo + (n - 1.0) * self.step
        } else {
            snapped
        };
        self.clean(snapped).clamp(lo, hi)
    }

    fn clean(self, value: f32) -> f32 {
        let mut scale = 1.0;
        for _ in 0..=9 {
            let rounded = |v: f32| (v * scale).round() / scale;
            if rounded(self.first()).to_bits() == self.first().to_bits()
                && rounded(self.step).to_bits() == self.step.to_bits()
            {
                let near = rounded(value);
                if (near - value).abs() <= self.step * SLACK {
                    return if near == 0.0 { 0.0 } else { near };
                }
                break;
            }
            scale *= 10.0;
        }
        value
    }

    pub fn by(self, value: f32, n: i32) -> f32 {
        let n = i16::try_from(n.clamp(-STEP_RANGE, STEP_RANGE)).unwrap_or(0);
        self.scrub(value, f32::from(n))
    }

    pub fn scrub(self, value: f32, steps: f32) -> f32 {
        let start = self.snap(value);
        let mut count = steps.trunc();
        if (count > 0.0 && start > value) || (count < 0.0 && start < value) {
            count -= count.signum();
        }
        self.snap(start + count * self.increment())
    }

    pub fn end(self, max: bool) -> f32 {
        if max { self.last() } else { self.first() }
    }

    pub fn can_step(self, value: f32, n: i32) -> bool {
        let v = self.clamp(value);
        match n.signum() {
            -1 => v > self.first(),
            1 => v < self.last(),
            _ => false,
        }
    }

    pub fn buttons(self, value: f32) -> StepButtons {
        StepButtons {
            fewer: self.can_step(value, -1),
            more: self.can_step(value, 1),
        }
    }

    pub fn fraction(self, value: f32) -> f32 {
        let (lo, hi) = self.bounds();
        if hi <= lo {
            return 0.0;
        }
        ((self.clamp(value) - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    pub fn moved_by(self, from: f32, fraction: f32) -> f32 {
        let (lo, hi) = self.bounds();
        from + fraction * (hi - lo)
    }

    pub fn at(self, fraction: f32) -> f32 {
        let (lo, hi) = self.bounds();
        self.snap(lo + fraction.clamp(0.0, 1.0) * (hi - lo))
    }

    fn room(self, values: &[f32], thumb: usize) -> (f32, f32) {
        let (lo, hi) = (self.first(), self.last());
        let below = thumb.checked_sub(1).and_then(|i| values.get(i)).copied();
        let above = values.get(thumb + 1).copied();
        (below.unwrap_or(lo), above.unwrap_or(hi))
    }

    pub fn key(self, values: &[f32], thumb: usize, key: Key) -> Option<Vec<f32>> {
        if !self.valid() || !values.iter().all(|v| v.is_finite()) {
            return None;
        }
        let now = *values.get(thumb)?;
        let (below, above) = self.room(values, thumb);
        let gap = self.gap();
        let on_grid = self.snap(now);
        let next = match key {
            Key::Less => on_grid - self.increment(),
            Key::More => on_grid + self.increment(),
            Key::LessLarge => on_grid - self.large(),
            Key::MoreLarge => on_grid + self.large(),
            Key::Home if thumb == 0 => self.first(),
            Key::Home => below + gap,
            Key::End if thumb + 1 == values.len() => self.last(),
            Key::End => above - gap,
        };
        let next = self.clean(next).clamp(below, above.max(below));
        let touches_below = thumb > 0 && next - below < gap - self.step() * SLACK;
        let touches_above = thumb + 1 < values.len() && above - next < gap - self.step() * SLACK;
        if touches_below || touches_above || next.total_cmp(&now).is_eq() {
            return None;
        }
        let mut moved = values.to_vec();
        moved[thumb] = next;
        Some(moved)
    }

    pub fn drag(self, values: &[f32], thumb: usize, to: f32) -> Vec<f32> {
        let mut moved = values.to_vec();
        let count = moved.len();
        if thumb >= count || !self.valid() || !to.is_finite() {
            return moved;
        }
        let gap = self.gap();
        if times(gap, count - 1) > self.last() - self.first() + self.step() * SLACK {
            return moved;
        }
        let floor = self.first() + times(gap, thumb);
        let ceiling = self.last() - times(gap, count - 1 - thumb);
        moved[thumb] = self.snap(to).clamp(floor, ceiling.max(floor));
        for i in thumb + 1..count {
            moved[i] = moved[i].max(moved[i - 1] + gap);
        }
        for i in (0..thumb).rev() {
            moved[i] = moved[i].min(moved[i + 1] - gap);
        }
        moved
    }

    pub fn press(self, values: &[f32], enabled: &[bool], at: f32) -> Option<(usize, Vec<f32>)> {
        let thumb = nearest(values, enabled, at)?;
        Some((thumb, self.drag(values, thumb, at)))
    }
}

/// The fraction of a thumb's travel at a point on the track. `inset` is the
/// space each end keeps free, half a thumb when thumbs stop at the edges.
pub fn travel(at: f32, length: f32, inset: f32) -> f32 {
    let span = length - 2.0 * inset;
    if span > 0.0 { (at - inset) / span } else { 0.0 }
}

fn times(gap: f32, n: usize) -> f32 {
    gap * f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

pub fn nearest(values: &[f32], enabled: &[bool], at: f32) -> Option<usize> {
    let open = |i: &usize| enabled.get(*i).copied().unwrap_or(true);
    let distance = |i: usize| (values[i] - at).abs();
    let best = (0..values.len())
        .filter(open)
        .map(distance)
        .fold(f32::INFINITY, f32::min);
    let tied: Vec<usize> = (0..values.len())
        .filter(open)
        .filter(|&i| distance(i) <= best)
        .collect();
    let stacked = tied
        .windows(2)
        .all(|pair| values[pair[0]].total_cmp(&values[pair[1]]).is_eq());
    match (tied.first(), tied.last()) {
        (Some(&first), Some(_)) if stacked && at < values[first] => Some(first),
        (Some(_), Some(&last)) => Some(last),
        (None, _) | (_, None) => None,
    }
}
