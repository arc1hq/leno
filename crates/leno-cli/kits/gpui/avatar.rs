// SPDX-License-Identifier: MIT-0

//! A person's picture, or their initials.

use std::panic::Location;

use gpui::{
    AnyElement, Div, ElementId, Hsla, ImageSource, ObjectFit, Role, SharedString, Stateful,
    StyleRefinement, div, img, prelude::*, px,
};
pub use leno_gpui::avatar::initials;

use super::{
    style::{Theme, restyle, ring, typography},
    theme,
};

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

#[must_use]
pub struct Avatar {
    theme: Theme,
    name: SharedString,
    size: AvatarSize,
    image: Option<ImageSource>,
    badge: Option<(Hsla, SharedString)>,
    rtl: bool,
    fallback_style: StyleRefinement,
}

impl Avatar {
    /// The name labels the picture and supplies the initials.
    pub fn new(theme: Theme, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            name: name.into(),
            size: AvatarSize::default(),
            image: None,
            badge: None,
            rtl: false,
            fallback_style: StyleRefinement::default(),
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Show a picture. The initials stand in if it fails, and while it loads
    /// once that takes longer than a moment.
    pub fn image(mut self, source: impl Into<ImageSource>) -> Self {
        self.image = Some(source.into());
        self
    }

    /// Mark a status with a dot at the bottom trailing corner. The label joins
    /// the accessible name.
    pub fn badge(mut self, color: impl Into<Hsla>, label: impl Into<SharedString>) -> Self {
        self.badge = Some((color.into(), label.into()));
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle the initials and the circle behind them.
    pub fn style_fallback(
        mut self,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.fallback_style = style(self.fallback_style);
        self
    }

    /// The ID comes from the name and this call's place in the source. Chain
    /// `id` if one name repeats inside one parent.
    #[track_caller]
    pub fn build(self) -> Stateful<Div> {
        let caller = ElementId::CodeLocation(*Location::caller());
        let id = (caller, self.name.clone());
        self.face(id.into())
    }

    fn face(self, id: ElementId) -> Stateful<Div> {
        let t = self.theme;
        let m = self.size.metrics(&t);
        let name = match &self.badge {
            Some((_, status)) => format!("{}, {status}", self.name).into(),
            None => self.name.clone(),
        };
        let letters = SharedString::from(initials(&self.name));
        let style = self.fallback_style;
        let fallback = move || -> AnyElement {
            restyle(disc(&t, self.size), &style)
                .debug_selector(|| "avatar-fallback".into())
                .child(letters.clone())
                .into_any_element()
        };
        let face = match self.image {
            Some(source) => img(source)
                .id("image")
                .debug_selector(|| "avatar-image".into())
                .size_full()
                .rounded_full()
                .bg(t.soft)
                .object_fit(ObjectFit::Cover)
                .with_loading(fallback.clone())
                .with_fallback(fallback)
                .into_any_element(),
            None => fallback(),
        };
        let dot = self.badge.map(|(color, _)| {
            div()
                .debug_selector(|| "avatar-badge".into())
                .absolute()
                .bottom_0()
                .when_else(self.rtl, Styled::left_0, Styled::right_0)
                .size(px(m.badge))
                .rounded_full()
                .bg(color)
                .shadow(vec![ring(t.bg, t.metrics.avatar.cutout)])
        });
        base(id, name, m.size)
            .child(face)
            .child(edge(&t))
            .children(dot)
    }
}

fn base(id: ElementId, name: SharedString, side: f32) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Image)
        .aria_label(name)
        .relative()
        .flex_none()
        .size(px(side))
        .rounded_full()
}

fn disc(t: &Theme, size: AvatarSize) -> Div {
    typography(div(), size.metrics(t).font)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .whitespace_nowrap()
        .bg(t.soft)
        .text_color(t.muted)
}

/// A hairline over the picture, which would cover an inset shadow.
fn edge(t: &Theme) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded_full()
        .border_1()
        .border_color(t.border)
}

/// Overlapping avatars with a tally for those that do not fit.
#[must_use]
pub struct AvatarGroup {
    theme: Theme,
    label: SharedString,
    size: AvatarSize,
    max: usize,
    rtl: bool,
}

impl AvatarGroup {
    pub fn new(theme: Theme, label: impl Into<SharedString>) -> Self {
        Self {
            theme,
            label: label.into(),
            size: AvatarSize::default(),
            max: usize::MAX,
            rtl: false,
        }
    }

    /// The size of every avatar in the group.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Show this many and count the rest.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// The ID comes from the label and this call's place in the source.
    #[track_caller]
    pub fn build(self, avatars: impl IntoIterator<Item = Avatar>) -> Stateful<Div> {
        let caller = ElementId::CodeLocation(*Location::caller());
        let t = &self.theme;
        let mut shown: Vec<_> = avatars.into_iter().collect();
        let rest = shown.len().saturating_sub(self.max);
        shown.truncate(self.max);
        let faces = shown.into_iter().enumerate().map(|(at, avatar)| {
            avatar
                .size(self.size)
                .rtl(self.rtl)
                .face(ElementId::named_usize("avatar", at))
        });
        let tally = (rest > 0).then(|| {
            let side = self.size.metrics(t).size;
            base("more".into(), format!("{rest} more").into(), side)
                .debug_selector(|| "avatar-tally".into())
                .child(disc(t, self.size).child(format!("+{rest}")))
                .child(edge(t))
        });
        let m = t.metrics.avatar;
        let members = faces.chain(tally).enumerate().map(|(at, face)| {
            face.shadow(vec![ring(t.bg, m.cutout)]).when(at > 0, |el| {
                if self.rtl {
                    el.mr(px(-m.overlap))
                } else {
                    el.ml(px(-m.overlap))
                }
            })
        });
        div()
            .id((caller, self.label.clone()))
            .role(Role::Group)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .self_start()
            .items_center()
            .when(self.rtl, Styled::flex_row_reverse)
            .children(members)
    }
}
