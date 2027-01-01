// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::Point;
use std::f64::consts::TAU;

pub fn rubber_band(overshoot: f32, dimension: f32) -> f32 {
    resist(overshoot, dimension, 0.55)
}

pub fn resist(overshoot: f32, dimension: f32, coefficient: f32) -> f32 {
    if overshoot <= 0.0 || dimension <= 0.0 || coefficient <= 0.0 {
        return 0.0;
    }
    dimension / (1.0 + dimension / (coefficient * overshoot))
}

/// The travel that [`resist`] shows as `shown`, to pick something up inside the
/// band without a jump.
pub fn unresist(shown: f32, dimension: f32, coefficient: f32) -> f32 {
    if shown <= 0.0 || dimension <= 0.0 || coefficient <= 0.0 {
        return 0.0;
    }
    let ratio = (shown / dimension).min(0.999);
    dimension * ratio / (coefficient * (1.0 - ratio))
}

/// How fast [`resist`] moves for each unit of travel, to hand its speed on to a
/// spring.
pub fn resist_slope(overshoot: f32, dimension: f32, coefficient: f32) -> f32 {
    if overshoot <= 0.0 || dimension <= 0.0 {
        return 1.0;
    }
    let base = overshoot * coefficient / dimension + 1.0;
    coefficient / (base * base)
}

pub fn project_distance(velocity: f32, rate: f32) -> Option<f32> {
    ((0.0..1.0).contains(&rate) && velocity.is_finite()).then(|| velocity * rate / (1.0 - rate))
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a sector is a rounded nonnegative fraction of a turn"
)]
pub fn sector_of([x, y]: Point, count: usize, dead_zone: f32, start_turns: f32) -> Option<usize> {
    if count == 0
        || !x.is_finite()
        || !y.is_finite()
        || !start_turns.is_finite()
        || x.hypot(y) < dead_zone
    {
        return None;
    }
    let turn = (f64::from(x).atan2(-f64::from(y)) / TAU - f64::from(start_turns)).rem_euclid(1.0);
    Some((turn * count as f64).round() as usize % count)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    displacement: f64,
    velocity: f64,
    frequency: f64,
    damping: f64,
}

impl Spring {
    pub fn new(
        response_seconds: f64,
        damping_ratio: f64,
        displacement: f64,
        velocity_per_ms: f64,
    ) -> Option<Self> {
        if response_seconds <= 0.0
            || damping_ratio < 0.0
            || ![
                response_seconds,
                damping_ratio,
                displacement,
                velocity_per_ms,
            ]
            .into_iter()
            .all(f64::is_finite)
        {
            return None;
        }
        Some(Self {
            displacement,
            velocity: velocity_per_ms,
            frequency: TAU / (response_seconds * 1000.0),
            damping: damping_ratio,
        })
    }

    pub fn sample(&self, elapsed_ms: f64) -> (f64, f64) {
        let t = elapsed_ms.max(0.0);
        let w = self.frequency;
        let rate = w * self.damping;
        let initial = self.displacement;
        let speed = self.velocity;
        let b = speed + rate * initial;
        if (self.damping - 1.0).abs() < 1e-6 {
            let decay = (-w * t).exp();
            let slope = speed + w * initial;
            return (
                decay * (initial + slope * t),
                decay * (speed - w * slope * t),
            );
        }
        if self.damping < 1.0 {
            let oscillation = (w * w - rate * rate).sqrt();
            let (sin, cos) = (oscillation * t).sin_cos();
            let decay = (-rate * t).exp();
            let x = initial * cos + b * sin / oscillation;
            return (
                decay * x,
                decay * (b * cos - initial * oscillation * sin - rate * x),
            );
        }
        let fast = -rate - (rate * rate - w * w).sqrt();
        let slow = w * w / fast;
        let weight = (speed - fast * initial) / (slow - fast);
        let a = weight * (slow * t).exp();
        let b = (initial - weight) * (fast * t).exp();
        (a + b, slow * a + fast * b)
    }
}

#[cfg(test)]
mod tests;
