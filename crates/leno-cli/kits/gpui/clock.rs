// SPDX-License-Identifier: MIT-0

//! One clock for every repeating animation.

use gpui::{App, Global, Window};
use web_time::Instant;

/// How far a repeating cycle is through its period. Every cycle in the app
/// keeps the same time. GPUI holds its own animations still when motion is
/// reduced, but a fade in place is safe to keep.
pub(crate) fn phase(seconds: f32, window: &Window, cx: &mut App) -> f32 {
    let now = cx.background_executor().now();
    let start = cx.default_global::<Clock>().0.get_or_insert(now);
    let elapsed = now.saturating_duration_since(*start).as_secs_f64();
    window.request_animation_frame();
    if seconds <= 0. {
        return 0.;
    }
    let seconds = f64::from(seconds);
    narrow(elapsed % seconds / seconds)
}

#[derive(Default)]
struct Clock(Option<Instant>);

impl Global for Clock {}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a fraction is within f32's range"
)]
pub(crate) fn narrow(fraction: f64) -> f32 {
    fraction as f32
}
