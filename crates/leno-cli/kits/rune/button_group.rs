// SPDX-License-Identifier: MIT-0

//! Buttons joined in one row.

use super::controls::Controls;
use super::style::disable_if;
use super::theme::{FOCUS, SHADOW};
use leno_rune::button::Status;
use rune::{El, Shadow, el, row};

impl Controls<'_> {
    /// Join independently bound buttons in one named horizontal group. The
    /// group flattens interior corners and insets focus rings.
    /// Each member retains its own status, label and Tab stop. Disabling the
    /// group additionally blocks interaction across the entire row.
    pub fn button_group(&self, name: &str, buttons: impl IntoIterator<Item = El>) -> El {
        let d = self.button_size.metrics(&self.theme);
        let mut group = row().role("group").label(name).h(d.height).center_y();
        let mut buttons = buttons.into_iter().enumerate().peekable();
        let mut joined = false;
        while let Some((index, button)) = buttons.next() {
            let left = if index == 0 { d.radius } else { 0.0 };
            let right = if buttons.peek().is_none() {
                d.radius
            } else {
                0.0
            };
            joined |= index > 0 || buttons.peek().is_some();
            if index > 0 {
                group = group.child(
                    el().w(1.0)
                        .h(d.height)
                        .fill(self.theme.key_edge)
                        .a11y_hidden(),
                );
            }
            let child = button.corners([left, right, right, left]).focus_ring(
                FOCUS.width,
                -FOCUS.width,
                self.theme.focus,
            );
            let child = disable_if(child, self.status == Status::Disabled);
            group = group.child(if joined {
                row().clip_corners([left, right, right, left]).child(child)
            } else {
                child
            });
        }
        if joined {
            group = group
                .radius(d.radius)
                .shadow_outside()
                .shadow(SHADOW.button.y, SHADOW.button.blur, self.theme.key_drop)
                .box_shadow(Shadow {
                    spread: 1.0,
                    color: self.theme.key_edge,
                    ..Shadow::default()
                });
        }
        group.disabled(self.status == Status::Disabled)
    }
}
