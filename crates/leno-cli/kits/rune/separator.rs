// SPDX-License-Identifier: MIT-0

//! A thin line between groups of content.

use super::style::Theme;
use leno_rune::separator;
use rune::{El, Orientation, el};

/// A line across its parent.
#[must_use]
pub struct Separator {
    theme: Theme,
    orientation: Orientation,
}

impl Separator {
    /// Divide what is above from what is below. The line fills its parent's width.
    pub fn horizontal(theme: Theme) -> Self {
        Self {
            theme,
            orientation: Orientation::Horizontal,
        }
    }

    /// Divide neighbors in a row. The line stretches to the row's height.
    pub fn vertical(theme: Theme) -> Self {
        Self {
            theme,
            orientation: Orientation::Vertical,
        }
    }

    pub fn build(self) -> El {
        let thick = self.theme.metrics.separator;
        let line = match self.orientation {
            Orientation::Horizontal => el().w_full().h(thick),
            Orientation::Vertical => el().w(thick).self_stretch(),
        };
        separator::separator(line.fill(self.theme.border), self.orientation)
    }
}
