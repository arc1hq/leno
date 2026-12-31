// SPDX-License-Identifier: MIT-0

//! The settings that buttons, checkboxes, radios and switches share.

use super::style::{Part, Theme};
use super::theme::{Control, Density};

pub use leno_rune::button::Status;

/// Appearance and availability for a set of actions and choices.
///
/// The same settings may be reused with any Rune application state.
#[derive(Clone, Copy)]
pub struct Controls<'a> {
    pub(crate) theme: Theme,
    pub(crate) status: Status,
    pub(crate) button_size: ButtonSize,
    pub(crate) label_style: Option<Part<'a>>,
    pub(crate) icon_style: Option<Part<'a>>,
}

impl Controls<'_> {
    /// Start with enabled controls at the theme density.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            status: Status::Enabled,
            button_size: ButtonSize::Default,
            label_style: None,
            icon_style: None,
        }
    }

    /// Choose compact dimensions for a dense layout.
    #[must_use]
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    #[must_use]
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    /// Choose the interaction policy, including focusable busy and read-only states.
    #[must_use]
    pub fn status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    /// Switch between fully disabled and enabled controls.
    #[must_use]
    pub fn disabled(self, disabled: bool) -> Self {
        self.status(if disabled {
            Status::Disabled
        } else {
            Status::Enabled
        })
    }

    /// Set the size of buttons and button groups. Other controls retain the view density.
    #[must_use]
    pub fn button_size(mut self, size: ButtonSize) -> Self {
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
