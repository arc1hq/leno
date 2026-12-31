// SPDX-License-Identifier: MIT-0

//! A short status or count in a pill.

use std::panic::Location;

use gpui::{
    AnyElement, Div, ElementId, Hsla, Role, SharedString, Stateful, StyleRefinement, div,
    prelude::*, px,
};

use super::style::{Theme, restyle, typography};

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
    pub ink: Hsla,
    pub fill: Hsla,
    pub edge: Hsla,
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

#[must_use]
pub struct Badge {
    theme: Theme,
    text: SharedString,
    kind: BadgeKind,
    icon: Option<AnyElement>,
    rtl: bool,
    label_style: StyleRefinement,
    icon_style: StyleRefinement,
}

impl Badge {
    pub fn new(theme: Theme, text: impl Into<SharedString>) -> Self {
        Self {
            theme,
            text: text.into(),
            kind: BadgeKind::default(),
            icon: None,
            rtl: false,
            label_style: StyleRefinement::default(),
            icon_style: StyleRefinement::default(),
        }
    }

    pub fn kind(mut self, kind: BadgeKind) -> Self {
        self.kind = kind;
        self
    }

    /// Place a decorative icon before the text. Color it with [`BadgeKind::colors`].
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle the text.
    pub fn style_label(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.label_style = style(self.label_style);
        self
    }

    /// Restyle the box that centers the icon.
    pub fn style_icon(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.icon_style = style(self.icon_style);
        self
    }

    /// The badge's ID comes from its text and this call's place in the source.
    /// Chain `id` if the same text repeats inside one parent.
    #[track_caller]
    pub fn build(self) -> Stateful<Div> {
        let m = self.theme.metrics.badge;
        let colors = self.kind.colors(&self.theme);
        let caller = ElementId::CodeLocation(*Location::caller());
        let start = if self.icon.is_some() {
            m.icon_padding
        } else {
            m.padding
        };
        let (left, right) = if self.rtl {
            (m.padding, start)
        } else {
            (start, m.padding)
        };
        // The edge is part of the height and of the padding.
        let icon = self.icon.map(|icon| {
            let slot = div()
                .debug_selector(|| "badge-icon".into())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(m.icon));
            restyle(slot, &self.icon_style).child(icon)
        });
        let label = div().debug_selector(|| "badge-label".into());
        typography(div(), m.font)
            .id((caller, self.text.clone()))
            .role(Role::Label)
            .aria_label(self.text.clone())
            .aria_value(self.text.clone())
            .flex()
            .flex_none()
            .self_start()
            .items_center()
            .when(self.rtl, Styled::flex_row_reverse)
            .h(px(m.height))
            .gap(px(m.gap))
            .pl(px(left - 1.))
            .pr(px(right - 1.))
            .rounded_full()
            .border_1()
            .border_color(colors.edge)
            .bg(colors.fill)
            .text_color(colors.ink)
            .whitespace_nowrap()
            .children(icon)
            .child(restyle(label, &self.label_style).child(self.text))
    }
}
