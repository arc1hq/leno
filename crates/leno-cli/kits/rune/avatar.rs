// SPDX-License-Identifier: MIT-0

//! A person or a team as a picture or initials.

use super::style::{Part, Theme, restyle, text_style};
use super::theme;
use leno_rune::avatar::initials;
use rune::{Color, El, Shadow, el, row, text};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AvatarSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl AvatarSize {
    pub const fn metrics(self, theme: &Theme) -> theme::Avatar {
        match self {
            Self::Sm => theme.metrics.avatar.sm,
            Self::Md => theme.metrics.avatar.md,
            Self::Lg => theme.metrics.avatar.lg,
        }
    }
}

/// A round picture. Until the app supplies one, the name's initials show.
#[must_use]
pub struct Avatar<'a> {
    theme: Theme,
    name: &'a str,
    size: AvatarSize,
    image: Option<El>,
    badge: Option<(Color, &'a str)>,
    fallback_style: Option<Part<'a>>,
}

impl<'a> Avatar<'a> {
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            size: AvatarSize::default(),
            image: None,
            badge: None,
            fallback_style: None,
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Cover the initials with a picture. Pass it once it has loaded.
    pub fn image(mut self, image: impl Into<Option<El>>) -> Self {
        self.image = image.into();
        self
    }

    /// Mark a status in the corner. The label joins the avatar's name.
    pub fn badge(mut self, color: Color, label: &'a str) -> Self {
        self.badge = Some((color, label));
        self
    }

    /// Restyle the initials and the circle behind them.
    pub fn style_fallback(mut self, style: Part<'a>) -> Self {
        self.fallback_style = Some(style);
        self
    }

    pub fn build(self) -> El {
        let t = &self.theme;
        let m = self.size.metrics(t);
        let name = match self.badge {
            Some((_, status)) => format!("{}, {status}", self.name),
            None => self.name.to_owned(),
        };
        let face = match self.image {
            Some(image) => el()
                .size(m.size, m.size)
                .clip_corners([m.size / 2.0; 4])
                .child(image.size(m.size, m.size)),
            None => restyle(disc(t, self.size, initials(self.name)), self.fallback_style),
        };
        let cutout = t.metrics.avatar.cutout;
        let hole = m.badge + 2.0 * cutout;
        el().size(m.size, m.size)
            .radius(m.size / 2.0)
            .role("image")
            .label(name)
            .child(face.a11y_hidden())
            .child(edge(t, m.size))
            .children(self.badge.map(|(color, _)| {
                row()
                    .key("badge")
                    .pin(None, None, Some(-cutout), Some(-cutout))
                    .size(hole, hole)
                    .center()
                    .radius(hole / 2.0)
                    .fill(t.bg)
                    .a11y_hidden()
                    .child(
                        el().size(m.badge, m.badge)
                            .radius(m.badge / 2.0)
                            .fill(color),
                    )
            }))
    }
}

/// Text centered on a filled circle, in one element so that a style reaches both.
fn disc(theme: &Theme, size: AvatarSize, value: String) -> El {
    let m = size.metrics(theme);
    text(value)
        .font(text_style(m.font))
        .color(theme.muted)
        .align(rune::Align::Center)
        .align_y(rune::Align::Center)
        .size(m.size, m.size)
        .radius(m.size / 2.0)
        .fill(theme.soft)
}

fn edge(theme: &Theme, size: f32) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(size / 2.0)
        .border(1.0, theme.border)
        .a11y_hidden()
}

/// Overlapping avatars of one size.
#[must_use]
pub struct AvatarGroup<'a> {
    theme: Theme,
    label: &'a str,
    size: AvatarSize,
    max: usize,
}

impl<'a> AvatarGroup<'a> {
    pub fn new(theme: Theme, label: &'a str) -> Self {
        Self {
            theme,
            label,
            size: AvatarSize::default(),
            max: usize::MAX,
        }
    }

    /// Set the size of every avatar in the group.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Show this many avatars and count the rest.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    pub fn build<'b>(self, avatars: impl IntoIterator<Item = Avatar<'b>>) -> El {
        let t = &self.theme;
        let m = self.size.metrics(t);
        let mut members: Vec<El> = Vec::new();
        let mut rest = 0_usize;
        for avatar in avatars {
            if members.len() < self.max {
                members.push(avatar.size(self.size).build());
            } else {
                rest += 1;
            }
        }
        if rest > 0 {
            members.push(
                el().size(m.size, m.size)
                    .radius(m.size / 2.0)
                    .role("image")
                    .label(format!("{rest} more"))
                    .child(disc(t, self.size, format!("+{rest}")).a11y_hidden())
                    .child(edge(t, m.size)),
            );
        }
        let sizes = t.metrics.avatar;
        row().center_y().role("group").label(self.label).children(
            members.into_iter().enumerate().map(|(at, member)| {
                let member = member.box_shadow(Shadow {
                    spread: sizes.cutout,
                    color: t.bg,
                    ..Shadow::default()
                });
                if at == 0 {
                    member
                } else {
                    member.ml(-sizes.overlap)
                }
            }),
        )
    }
}
