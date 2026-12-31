// SPDX-License-Identifier: MIT-0

//! The row that a checkbox, radio and switch share.

use super::controls::Controls;
use super::style::{label, transition};
use super::theme::{DISABLED, FOCUS, MOTION, SPACE};
use leno_rune::button::Status;
use rune::{El, Transition, row};

impl Controls<'_> {
    pub(crate) fn choice(&self, key: &str, name: &str, mark: El) -> El {
        let font = self.theme.sizes().choice.font;
        let base = row()
            .self_start()
            .key(key)
            .label(name)
            .center_y()
            .gap(SPACE.inline)
            .radius(self.theme.radii.sm)
            .focus_ring(FOCUS.width, SPACE.tight, self.theme.focus)
            .child(mark.a11y_hidden())
            .child(label(name, font, self.theme.ink).a11y_hidden());
        if self.status == Status::Enabled {
            base.hover_group_pointer().hover_tracks_bounds()
        } else {
            base.opacity(DISABLED)
        }
    }

    pub(crate) fn indicator(&self, key: &str, glyph: El) -> El {
        glyph
            .key(format!("{key}-indicator"))
            .a11y_hidden()
            .transition(transition(
                Transition::scale(MOTION.mark_scale).allow_small_scale(),
                MOTION.control,
                MOTION.control,
                self.theme.motion_scale(),
            ))
    }
}
