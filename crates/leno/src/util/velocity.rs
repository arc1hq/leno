// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::Ms;

pub const RECENT: Ms = Ms(80);
pub const SHORTEST: Ms = Ms(50);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    at: Ms,
    travel: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Velocity {
    from: Sample,
    last: Sample,
}

impl Velocity {
    pub fn start(at: Ms, travel: f32) -> Velocity {
        let here = Sample { at, travel };
        Velocity {
            from: here,
            last: here,
        }
    }

    pub fn push(&mut self, at: Ms, travel: f32) {
        if at.since(self.from.at) > RECENT {
            self.from = self.last;
        }
        self.last = Sample { at, travel };
    }

    pub fn speed(&self, now: Ms) -> f32 {
        let span = now.since(self.from.at).max(SHORTEST);
        let gone = self.last.travel - self.from.travel;
        narrow(f64::from(gone) / span.as_secs())
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "points a second over at least SHORTEST, well inside f32"
)]
fn narrow(speed: f64) -> f32 {
    speed as f32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracking {
    pub horizon: Ms,
    pub stale_after: Ms,
    pub max_speed: f32,
    pub capacity: usize,
}

impl Default for Tracking {
    fn default() -> Self {
        Self {
            horizon: Ms(70),
            stale_after: Ms(40),
            max_speed: 8.0,
            capacity: 20,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VelocityTracker {
    config: Tracking,
    samples: std::collections::VecDeque<Sample>,
}

impl Default for VelocityTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl VelocityTracker {
    pub fn new() -> Self {
        Self::with_config(Tracking::default())
    }

    pub fn with_config(config: Tracking) -> Self {
        Self {
            config,
            samples: std::collections::VecDeque::with_capacity(config.capacity.min(256)),
        }
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    pub fn add(&mut self, at: Ms, travel: f32) {
        if self.config.capacity == 0
            || !travel.is_finite()
            || self.samples.back().is_some_and(|s| at <= s.at)
        {
            return;
        }
        while self.samples.len() >= self.config.capacity
            || self
                .samples
                .front()
                .is_some_and(|s| at.since(s.at) > self.config.horizon)
        {
            self.samples.pop_front();
        }
        self.samples.push_back(Sample { at, travel });
    }

    pub fn velocity(&self, now: Ms) -> f32 {
        let Some(last) = self.samples.back() else {
            return 0.0;
        };
        if self.samples.len() < 2 || now.since(last.at) > self.config.stale_after {
            return 0.0;
        }
        let mut n = 0.0;
        let mut time = 0.0;
        let mut squared = 0.0;
        let mut cubed = 0.0;
        let mut fourth = 0.0;
        let mut pos = 0.0;
        let mut linear = 0.0;
        let mut quadratic = 0.0;
        for sample in &self.samples {
            let t = -last.at.since(sample.at).as_secs() * 1000.0;
            let offset = f64::from(sample.travel) - f64::from(last.travel);
            let square = t * t;
            n += 1.0;
            time += t;
            squared += square;
            cubed += square * t;
            fourth += square * square;
            pos += offset;
            linear += t * offset;
            quadratic += square * offset;
        }
        let variance = squared - time * time / n;
        let cross = cubed - time * squared / n;
        let variance2 = fourth - squared * squared / n;
        let slope = linear - pos * time / n;
        let curve = quadratic - pos * squared / n;
        let det = variance * variance2 - cross * cross;
        let speed = if self.samples.len() >= 4 && det > 1e-9 {
            (slope * variance2 - curve * cross) / det
        } else if variance > 0.0 {
            slope / variance
        } else {
            0.0
        };
        let limit = self.config.max_speed.max(0.0);
        narrow(speed).clamp(-limit, limit)
    }
}

#[cfg(test)]
mod tests;
