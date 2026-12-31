// SPDX-License-Identifier: MIT-0

//! A short status or count beside other content.

use super::style::{Part, Theme, label, restyle};
use rune::{Color, El, Icon, icon, row};

/// What a badge says about its content. Only the last four carry a hue.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BadgeKind {
    Primary,
    #[default]
    Secondary,
    Outline,
    Info,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeColors {
    pub ink: Color,
    pub fill: Color,
    pub edge: Color,
}

impl BadgeKind {
    pub fn colors(self, theme: &Theme) -> BadgeColors {
        let (ink, fill, edge) = match self {
            Self::Primary => (theme.on_accent, theme.accent, theme.transparent),
            Self::Secondary => (theme.ink, theme.soft, theme.transparent),
            Self::Outline => (theme.ink, theme.transparent, theme.border),
            Self::Info => (theme.info, theme.info_soft, theme.info_edge),
            Self::Success => (theme.success, theme.success_soft, theme.success_edge),
            Self::Warning => (theme.warning, theme.warning_soft, theme.warning_edge),
            Self::Danger => (theme.error, theme.error_soft, theme.error_edge),
        };
        BadgeColors { ink, fill, edge }
    }
}

/// A pill as wide as its text.
#[must_use]
pub struct Badge<'a> {
    theme: Theme,
    text: &'a str,
    kind: BadgeKind,
    icon: Option<&'static Icon>,
    label_style: Option<Part<'a>>,
    icon_style: Option<Part<'a>>,
}

impl<'a> Badge<'a> {
    pub fn new(theme: Theme, text: &'a str) -> Self {
        Self {
            theme,
            text,
            kind: BadgeKind::default(),
            icon: None,
            label_style: None,
            icon_style: None,
        }
    }

    /// Choose the colors. The default is `Secondary`.
    pub fn kind(mut self, kind: BadgeKind) -> Self {
        self.kind = kind;
        self
    }

    /// Lead with a decorative icon.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Restyle the text.
    pub fn style_label(mut self, style: Part<'a>) -> Self {
        self.label_style = Some(style);
        self
    }

    /// Restyle the icon.
    pub fn style_icon(mut self, style: Part<'a>) -> Self {
        self.icon_style = Some(style);
        self
    }

    pub fn build(self) -> El {
        let m = self.theme.metrics.badge;
        let colors = self.kind.colors(&self.theme);
        let glyph = self
            .icon
            .map(|glyph| icon(glyph, m.icon).color(colors.ink).a11y_hidden());
        let lead = if glyph.is_some() {
            m.icon_padding
        } else {
            m.padding
        };
        row()
            .h(m.height)
            .pl(lead)
            .pr(m.padding)
            .gap(m.gap)
            .center_y()
            .radius(m.height / 2.0)
            .fill(colors.fill)
            .border(1.0, colors.edge)
            .children(glyph.map(|glyph| restyle(glyph, self.icon_style)))
            .child(restyle(
                label(self.text, m.font, colors.ink),
                self.label_style,
            ))
    }
}
