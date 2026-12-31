// SPDX-License-Identifier: MIT-0

//! The box around an editor or a select.

use super::style::{Theme, feedback};
use super::theme::{FOCUS, SHADOW, SPACE, inner_radius};
use leno_rune::button::Status;
use rune::{El, Icon, Shadow, TxHandler, icon, row};

pub(crate) fn field_line(theme: &Theme) -> El {
    let control = theme.control();
    row().center_y().h(control.height).pl(control.padding)
}

pub(crate) fn field_surface(
    theme: &Theme,
    content: El,
    focused: bool,
    invalid: bool,
    disabled: bool,
) -> El {
    let edge = if invalid {
        theme.field_error
    } else if focused && !disabled {
        theme.field_focus
    } else {
        theme.field_edge
    };
    let surface = content
        .fill(theme.field)
        .radius(theme.control().radius)
        .box_shadow(Shadow {
            y: SHADOW.field.y,
            blur: SHADOW.field.blur,
            spread: SHADOW.field.spread,
            color: theme.field_shadow,
            ..Shadow::default()
        })
        .border(1.0, edge);
    if disabled {
        return surface;
    }
    let halo = if invalid {
        theme.field_error_ring
    } else {
        theme.field_ring
    };
    let surface = surface.focus_within_ring(FOCUS.field_width, 0.0, halo);
    if focused || invalid {
        surface
    } else {
        surface
            .hover_tracks_bounds()
            .hover_border(theme.field_hover)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub focused: bool,
    pub invalid: bool,
    pub disabled: bool,
}

/// The box around an editor. A press beside the text focuses `target`.
pub(crate) fn field_box(theme: &Theme, line: El, target: &str, look: Look) -> El {
    let target = target.to_owned();
    field_surface(theme, line, look.focused, look.invalid, look.disabled)
        .cursor(if look.disabled {
            rune::Cursor::Default
        } else {
            rune::Cursor::Text
        })
        .w_full()
        .on_background_press(TxHandler::any(move |tx| tx.focus(target.clone(), false)))
}

/// A small flat button inside a field, before it is bound.
pub(crate) fn affix(theme: &Theme, key: &str, name: &str, glyph: &'static Icon) -> El {
    let control = theme.control();
    let size = control.height - 2.0 * SPACE.tight;
    let face = row()
        .key(key)
        .label(name)
        .size(size, size)
        .center()
        .radius(inner_radius(control.radius, SPACE.tight))
        .child(icon(glyph, control.icon).color(theme.ink).a11y_hidden());
    feedback(face, *theme, Status::Enabled, true)
}
