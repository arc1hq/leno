// SPDX-License-Identifier: MIT-0

//! The sunken track of toolbars, tables and tabs, and what rises from it.

use super::style::Theme;
use super::theme::inner_radius;
use rune::{El, Shadow};

/// Sink a bar into the page.
pub(crate) fn well(bar: El, theme: &Theme) -> El {
    bar.fill(theme.tab_track).box_shadow(Shadow {
        y: 1.0,
        blur: 1.5,
        inset: true,
        color: theme.tab_inset,
        ..Shadow::default()
    })
}

/// Raise one item above the well around it.
pub(crate) fn key(item: El, theme: &Theme) -> El {
    item.fill(theme.key_surface)
        .box_shadow(Shadow {
            y: 1.0,
            blur: 2.0,
            color: theme.tab_drop,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            spread: 0.5,
            color: theme.tab_edge,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 1.0,
            inset: true,
            color: theme.popup_highlight,
            ..Shadow::default()
        })
}

/// Raise a panel above the tray around it, `inset` from its edge.
pub(crate) fn panel(base: El, theme: &Theme, inset: f32) -> El {
    base.w_full()
        .fill(theme.surface)
        .radius(inner_radius(theme.radii.xl, inset))
        .box_shadow(Shadow {
            y: 1.0,
            blur: 2.0,
            color: theme.tab_drop,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            spread: 0.5,
            color: theme.tab_edge,
            ..Shadow::default()
        })
}
