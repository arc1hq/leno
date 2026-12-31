// SPDX-License-Identifier: MIT-0

//! Your colors, sizes and spacing. Every component reads them from here.

pub use leno_theme::*;

// Spacing. A constant in this file replaces the one from `leno_theme`.
// pub const SPACE: Spacing = Spacing { stack: 10.0, ..leno_theme::SPACE };

/// The style to pass to components, in light or dark mode.
pub fn theme(dark: bool) -> super::style::Theme {
    let colors = Palette::new(dark);
    // Accent color: at rest, under the pointer, and the text on it.
    // let colors = colors.with_accent(Color::srgb(0x4f_46_e5), Color::srgb(0x43_38_ca), Color::srgb(0xff_ff_ff));

    let mut theme = super::style::palette(colors);
    theme.density = Density::Regular;
    // The size of one component.
    // theme.metrics.button.sm.height = 26.0;
    theme
}
