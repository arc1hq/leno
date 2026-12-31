// SPDX-License-Identifier: MIT-0

//! Settings shared by buttons and choices.

pub use leno_gpui::choices::Status;

use super::{
    style::Theme,
    theme::{Control, Density},
};

/// Builds buttons and choices for one theme. Each component file adds its own methods.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Controls {
    pub(crate) theme: Theme,
    pub(crate) status: Status,
    pub(crate) button_size: ButtonSize,
}

impl Controls {
    pub const fn new(theme: Theme) -> Self {
        Self {
            theme,
            status: Status::Enabled,
            button_size: ButtonSize::Default,
        }
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    pub fn disabled(self, disabled: bool) -> Self {
        self.status(if disabled {
            Status::Disabled
        } else {
            Status::Enabled
        })
    }

    /// Override button sizing without affecting text fields or choices.
    pub const fn button_size(mut self, size: ButtonSize) -> Self {
        self.button_size = size;
        self
    }
}

/// Default follows view density. An explicit size overrides it for this button.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonSize {
    #[default]
    Default,
    Xs,
    Sm,
    Lg,
}

impl ButtonSize {
    pub const fn metrics(self, theme: &Theme) -> Control {
        let (size, radius) = match self {
            Self::Default => return theme.control(),
            Self::Xs => (theme.metrics.button.xs, theme.radii.md),
            Self::Sm => (theme.metrics.button.sm, theme.radii.md),
            Self::Lg => (theme.metrics.button.lg, theme.radii.lg),
        };
        size.control(radius)
    }
}
