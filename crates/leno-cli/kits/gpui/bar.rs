// SPDX-License-Identifier: MIT-0

//! The sunken track of a toolbar, menu bar or table, and the raised item on it.

use gpui::{BoxShadow, Styled, px};

use super::style::{Theme, ring};

/// Sink a bar into the page.
pub(crate) fn well<E: Styled>(bar: E, t: &Theme, radius: f32) -> E {
    bar.bg(t.tab_track).rounded(px(radius)).shadow(vec![
        BoxShadow::new(px(0.), px(1.), t.tab_inset)
            .blur_radius(px(1.5))
            .inset(),
    ])
}

/// Raise one item above the well around it.
pub(crate) fn key<E: Styled>(item: E, t: &Theme) -> E {
    item.bg(t.key_surface).shadow(vec![
        BoxShadow::new(px(0.), px(1.), t.tab_drop).blur_radius(px(2.)),
        ring(t.tab_edge, 0.5),
        BoxShadow::new(px(0.), px(1.), t.popup_highlight).inset(),
    ])
}
