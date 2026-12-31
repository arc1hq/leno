// SPDX-License-Identifier: MIT-0

//! Checkboxes, alone or stacked.

use super::controls::Controls;
use super::icons;
use super::theme::SPACE;
use leno_rune::checkbox;
use rune::{El, Tx, col, el, icon, row};

pub use leno_rune::checkbox::Checked;

impl Controls<'_> {
    /// Render an unchecked, checked or mixed value. Activating a mixed value proposes `true`.
    pub fn checkbox<S: 'static>(
        &self,
        key: &str,
        name: &str,
        checked: impl Into<Checked>,
        send: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let checked = checked.into();
        let t = &self.theme;
        let d = self.theme.sizes().choice.mark;
        let mark = row()
            .center()
            .size(d, d)
            .radius(self.theme.radii.sm)
            .shadow(1.0, 1.5, t.choice_shadow);
        let mark = match checked {
            Checked::Off => mark
                .fill(t.surface)
                .border(1.0, t.choice_edge)
                .group_border(t.choice_hover),
            Checked::Mixed => mark
                .fill(t.accent)
                .group_fill(t.accent_hover)
                .child(self.indicator(key, el().size(d - 6.0, 2.0).radius(1.0).fill(t.on_accent))),
            Checked::On => mark
                .fill(t.accent)
                .group_fill(t.accent_hover)
                .child(self.indicator(key, icon(&icons::CHECK, d - 2.0).color(t.on_accent))),
        };
        checkbox::bind(self.choice(key, name, mark), checked, self.status, send)
    }
}

/// Stack checkboxes with separate, label-sized hit targets.
pub fn checkbox_group(name: &str, items: impl IntoIterator<Item = El>) -> El {
    checkbox::group(
        col()
            .items_start()
            .gap(SPACE.stack)
            .label(name)
            .children(items),
    )
}
