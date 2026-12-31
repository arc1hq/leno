// SPDX-License-Identifier: MIT-0

//! One option in a list or menu.

use super::icons;
use super::style::{Theme, label};
use super::theme::{DISABLED, SPACE, TYPE};
use rune::{El, Shadow, icon, row};

/// The space between a field and its list of options.
pub(crate) const LIST_GAP: f32 = 4.0;

pub(crate) fn caret(t: &Theme, size: f32) -> El {
    icon(&icons::CARET_DOWN, size).color(t.muted).a11y_hidden()
}

pub(crate) fn option_row(theme: &Theme, height: f32, padding: f32) -> El {
    row()
        .center_y()
        .w_full()
        .h(height)
        .px(padding)
        .gap(SPACE.inline)
        .radius(theme.radii.md)
}

pub(crate) fn option(line: El, t: &Theme, name: &str, enabled: bool, active: bool) -> El {
    let line = line.child(
        label(name, TYPE.body, t.ink)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );
    if !enabled {
        return line.opacity(DISABLED);
    }
    if active { highlight(line, t) } else { line }
}

/// Mark a chosen option at the end of its row.
pub(crate) fn check(line: El, theme: &Theme) -> El {
    line.child(
        icon(&icons::CHECK, theme.control().icon)
            .color(theme.accent)
            .a11y_hidden(),
    )
}

fn highlight(item: El, theme: &Theme) -> El {
    item.fill(theme.item_highlight).box_shadow(Shadow {
        inset: true,
        spread: 1.0,
        color: theme.item_ring,
        ..Shadow::default()
    })
}
