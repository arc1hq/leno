// SPDX-License-Identifier: MIT-0

//! A line between groups of content.

use std::panic::Location;

use gpui::{Div, ElementId, Orientation, Role, Stateful, div, prelude::*, px};

use super::style::Theme;

/// A hairline across its parent.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Separator {
    theme: Theme,
    orientation: Orientation,
}

impl Separator {
    /// A line as wide as its parent.
    pub const fn horizontal(theme: Theme) -> Self {
        Self {
            theme,
            orientation: Orientation::Horizontal,
        }
    }

    /// A line that stretches to the height of the flex row it is in.
    pub const fn vertical(theme: Theme) -> Self {
        Self {
            theme,
            orientation: Orientation::Vertical,
        }
    }

    /// The line's ID comes from this call's place in the source. Chain `id` in a loop.
    #[track_caller]
    pub fn build(self) -> Stateful<Div> {
        let width = px(self.theme.metrics.separator);
        let line = div()
            .id(ElementId::CodeLocation(*Location::caller()))
            .role(Role::Splitter)
            .aria_orientation(self.orientation)
            .flex_none()
            .bg(self.theme.border);
        match self.orientation {
            Orientation::Horizontal => line.w_full().h(width),
            Orientation::Vertical => line.self_stretch().w(width),
        }
    }
}
