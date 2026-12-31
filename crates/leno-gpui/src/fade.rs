use std::cell::Cell;

use gpui::{App, Window};
use web_time::Instant;

/// The opacity of a surface that eases in when it opens and out when it closes.
#[derive(Default)]
pub(crate) struct Fade {
    open: Cell<bool>,
    start: Cell<Option<(Instant, f32)>>,
    opacity: Cell<f32>,
}

impl Fade {
    pub fn start(&self, cx: &App) {
        self.start
            .set(Some((cx.background_executor().now(), self.opacity.get())));
    }

    pub fn jump(&self, open: bool) {
        self.open.set(open);
        self.start.set(None);
        self.opacity.set(f32::from(open));
    }

    /// Like [`Self::step`], for a surface whose changes are not announced with
    /// [`Self::start`].
    pub fn follow(&self, open: bool, duration: f32, window: &Window, cx: &App) -> f32 {
        if self.open.replace(open) != open {
            self.start(cx);
        }
        self.step(open, duration, window, cx)
    }

    pub fn visible(&self) -> bool {
        self.opacity.get() > 0.
    }

    /// The opacity for this frame. Reduced motion skips the remaining fade.
    pub fn step(&self, open: bool, duration: f32, window: &Window, cx: &App) -> f32 {
        let end = f32::from(open);
        let opacity = if let Some((start, from)) = self.start.get()
            && duration.is_finite()
            && duration > 0.
            && !cx.reduce_motion()
            && (end - from).abs() > f32::EPSILON
        {
            let elapsed = cx
                .background_executor()
                .now()
                .saturating_duration_since(start);
            let phase = elapsed.as_secs_f32() / duration;
            if phase < 1. {
                window.request_animation_frame();
                end + (from - end) * (1. - phase).powi(3)
            } else {
                self.start.set(None);
                end
            }
        } else {
            self.start.set(None);
            end
        };
        self.opacity.set(opacity);
        opacity
    }
}
