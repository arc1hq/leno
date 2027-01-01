use std::f32::consts::TAU;

use gpui::{SpringConfig, SpringState};
use web_time::Instant;

/// A number that eases toward a moving target and keeps its velocity when the
/// target changes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spring {
    state: SpringState,
    target: f32,
    at: Option<Instant>,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            state: SpringState {
                position: value,
                velocity: 0.,
            },
            target: value,
            at: None,
        }
    }

    /// Start from a value that is already moving, in units per second.
    pub fn moving(value: f32, velocity: f32) -> Self {
        let mut spring = Self::new(value);
        spring.state.velocity = velocity;
        spring
    }

    /// Follow `target` from now on, also when no frame draws the way there.
    pub fn aim(&mut self, target: f32, now: Instant) {
        self.target = target;
        self.at = Some(now);
    }

    /// Move the spring and its target, such as when the place that it is
    /// measured from moves.
    pub fn shift(&mut self, by: f32) {
        self.state.position += by;
        self.target += by;
    }

    pub fn value(&self) -> f32 {
        self.state.position
    }

    pub fn is_at_rest(&self) -> bool {
        self.at.is_none()
    }

    /// Advance to `now`, then follow `target`. `seconds` is the spring's
    /// perceptual duration, and zero skips the motion. Returns whether another
    /// frame is needed.
    pub fn step(&mut self, target: f32, seconds: f32, near: f32, now: Instant) -> bool {
        if !seconds.is_finite() || seconds <= 0. {
            *self = Self::new(target);
            return false;
        }
        let frequency = TAU / seconds;
        let config = SpringConfig::new(frequency * frequency, 2. * frequency, 1.);
        if let Some(at) = self.at {
            let elapsed = now.saturating_duration_since(at).as_secs_f32();
            self.state = config.step(self.state, self.target, elapsed);
        }
        self.target = target;
        if config.is_settled(self.state, target, near) {
            *self = Self::new(target);
            return false;
        }
        self.at = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn retargeting_midway_continues_from_the_current_value_and_velocity() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut spring = Spring::new(0.);
        assert!(spring.step(100., 0.4, 0.1, at(0)));
        assert!(spring.value().abs() < f32::EPSILON);
        assert!(spring.step(100., 0.4, 0.1, at(100)));
        let midway = spring.value();
        assert!(midway > 20. && midway < 90., "{midway}");
        spring.step(0., 0.4, 0.1, at(100));
        assert!((spring.value() - midway).abs() < f32::EPSILON);
        spring.step(0., 0.4, 0.1, at(110));
        assert!(spring.value() > midway, "momentum carries it on");
        assert!(!spring.step(0., 0.4, 0.1, at(3_000)));
        assert!(spring.value().abs() < f32::EPSILON);
    }

    #[test]
    fn a_rested_spring_starts_from_the_frame_that_moves_it() {
        let start = Instant::now();
        let mut spring = Spring::new(5.);
        assert!(!spring.step(5., 0.4, 0.1, start));
        assert!(spring.step(50., 0.4, 0.1, start + Duration::from_secs(9)));
        assert!((spring.value() - 5.).abs() < f32::EPSILON);
        assert!(!spring.step(80., 0., 0.1, start));
        assert!((spring.value() - 80.).abs() < f32::EPSILON);
    }
}
