// SPDX-License-Identifier: MIT-0

//! A two-state switch.

use super::controls::Controls;
use super::style::spring;
use super::theme::{MOTION, SPACE};
use leno_rune::switch;
use rune::{El, Shadow, Transition, Tx, el};

impl Controls<'_> {
    /// Bind a two-state switch. Both track and visible label activate the same action.
    pub fn switch<S: 'static>(
        &self,
        key: &str,
        name: &str,
        on: bool,
        send: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let t = &self.theme;
        let metrics = self.theme.sizes().choice;
        let (width, height) = (metrics.track_width, metrics.track_height);
        let inset = 1.0;
        let knob = height - inset * 2.0;
        let spring = spring(MOTION.control, self.theme.motion_scale());
        let track = el()
            .key(format!("{key}-track"))
            .size(width, height)
            .radius(height / 2.0)
            .motion(spring)
            .transition(Transition::none())
            .fill(if on { t.accent } else { t.well })
            .group_fill(if on { t.accent_hover } else { t.well_hover })
            .child(
                el().key(format!("{key}-thumb"))
                    .absolute(if on { width - knob - inset } else { inset }, inset)
                    .size(knob, knob)
                    .radius(knob / 2.0)
                    .fill(if on { t.on_accent } else { t.thumb })
                    .gradient(t.thumb_shade.alpha(0.0), t.thumb_shade)
                    .box_shadow(Shadow {
                        spread: 0.5,
                        color: t.thumb_ring,
                        ..Shadow::default()
                    })
                    .transition(Transition::none())
                    .motion(spring)
                    .shadow(1.0, 1.0, t.thumb_shadow),
            );
        switch::bind(
            self.choice(key, name, track).gap(SPACE.stack),
            on,
            self.status,
            send,
        )
    }
}
