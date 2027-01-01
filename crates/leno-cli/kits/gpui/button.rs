// SPDX-License-Identifier: MIT-0

//! Buttons that run an action.

use std::borrow::Borrow;

use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Div, ElementId, Hsla, SharedString, Stateful, Window,
    div, linear_color_stop, linear_gradient, prelude::*, px,
};
use leno_gpui::choices::{self, Status};

use super::{
    controls::Controls,
    spinner::spinner,
    style::{Theme, ring, typography},
    theme::{Control, DISABLED, FOCUS, SHADOW},
};

/// Visual treatment of an action or a popup trigger.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonKind {
    Primary,
    Outline,
    Trigger,
    Danger,
    Secondary,
    Ghost,
    Link,
}

/// Color roles for a raised button. Render the gradient over the fill,
/// then apply the hover overlay once for hover and twice for press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonColors {
    pub ink: Hsla,
    pub fill: Hsla,
    pub top: Hsla,
    pub bottom: Hsla,
    pub edge: Hsla,
    pub highlight: Hsla,
    pub shadow: Hsla,
    pub hover: Hsla,
}

impl ButtonKind {
    pub const fn is_flat(self) -> bool {
        matches!(self, Self::Secondary | Self::Ghost | Self::Link)
    }

    /// Foreground for a label or icon, in the renderer's color space.
    pub fn ink(self, theme: impl Borrow<Theme>) -> Hsla {
        self.colors(theme.borrow()).ink
    }

    pub fn colors(self, theme: &Theme) -> ButtonColors {
        match self {
            Self::Secondary | Self::Ghost | Self::Link => ButtonColors {
                ink: if self == Self::Link {
                    theme.accent
                } else {
                    theme.ink
                },
                fill: if self == Self::Secondary {
                    theme.soft
                } else {
                    theme.transparent
                },
                top: theme.transparent,
                bottom: theme.transparent,
                edge: theme.transparent,
                highlight: theme.transparent,
                shadow: theme.transparent,
                hover: if self == Self::Link {
                    theme.transparent
                } else {
                    theme.hover
                },
            },
            Self::Primary => ButtonColors {
                ink: theme.on_accent,
                fill: theme.accent,
                top: theme.primary_top,
                bottom: theme.accent,
                edge: theme.primary_edge,
                highlight: theme.primary_highlight,
                shadow: theme.primary_drop,
                hover: theme.primary_hover,
            },
            Self::Danger => ButtonColors {
                ink: theme.on_danger,
                fill: theme.danger,
                top: theme.danger_top,
                bottom: theme.danger_bottom,
                edge: theme.danger_edge,
                highlight: theme.danger_highlight,
                shadow: theme.key_drop,
                hover: theme.danger_hover,
            },
            Self::Outline | Self::Trigger => ButtonColors {
                ink: theme.ink,
                fill: theme.key_surface,
                top: theme.key_top,
                bottom: theme.key_bottom,
                edge: theme.key_edge,
                highlight: theme.key_highlight,
                shadow: theme.key_drop,
                hover: theme.key_hover,
            },
        }
    }
}

/// Lay `tint` over `base`, which can be translucent itself.
pub(crate) fn overlay(base: Hsla, tint: Hsla) -> Hsla {
    let alpha = tint.a + base.a * (1. - tint.a);
    if alpha == 0. {
        return base;
    }
    base.blend(tint.alpha(tint.a / alpha)).alpha(alpha)
}

pub(crate) fn sized(face: Stateful<Div>, d: Control) -> Stateful<Div> {
    typography(face, d.font)
        .flex()
        .items_center()
        .justify_center()
        .self_start()
        .h(px(d.height))
        .px(px(d.padding))
        .gap(px(d.gap))
        .rounded(px(d.radius))
}

pub(crate) fn ringed(face: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    face.focus_visible(|s| {
        s.shadow(vec![
            ring(theme.focus, FOCUS.width + FOCUS.offset),
            ring(theme.bg, FOCUS.offset),
        ])
    })
}

pub(crate) fn is_muted(status: Status) -> bool {
    matches!(
        status,
        Status::Disabled | Status::Unavailable | Status::ReadOnly
    )
}

/// Apply a button surface to an already keyed control with custom content.
pub fn raised(
    base: Stateful<Div>,
    theme: &Theme,
    kind: ButtonKind,
    status: Status,
) -> Stateful<Div> {
    let muted = is_muted(status);
    let mut colors = kind.colors(theme);
    if muted && kind == ButtonKind::Primary {
        let fade = |color: Hsla| theme.bg.blend(color.opacity(DISABLED));
        colors.ink = fade(colors.ink);
        colors.top = fade(colors.top);
        colors.bottom = fade(colors.bottom);
        colors.edge = colors.edge.opacity(DISABLED);
        colors.highlight = colors.highlight.opacity(DISABLED);
        colors.shadow = colors.shadow.opacity(DISABLED);
    }
    let surface = ringed(base, theme)
        .text_color(colors.ink)
        .when(muted && kind != ButtonKind::Primary, |s| {
            s.opacity(DISABLED)
        });
    let hover = colors.hover;
    if kind.is_flat() {
        let hovered = overlay(colors.fill, hover);
        return surface
            .bg(colors.fill)
            .when(status == Status::Enabled, |s| {
                s.hover(|s| {
                    if kind == ButtonKind::Link {
                        s.underline()
                    } else {
                        s.bg(hovered)
                    }
                })
                .active(|s| s.bg(overlay(hovered, hover)))
            });
    }
    let (top, bottom) = if kind == ButtonKind::Primary {
        (colors.top, colors.bottom)
    } else {
        (
            colors.fill.blend(colors.top),
            colors.fill.blend(colors.bottom),
        )
    };
    let gradient = |start, end| {
        linear_gradient(
            180.,
            linear_color_stop(start, 0.),
            linear_color_stop(end, 1.),
        )
    };
    let surface = surface
        .bg(gradient(top, bottom))
        .border_1()
        .border_color(colors.edge)
        .shadow(vec![
            BoxShadow::new(px(0.), px(SHADOW.button.y), colors.shadow)
                .blur_radius(px(SHADOW.button.blur)),
            BoxShadow::new(px(0.), px(1.), colors.highlight).inset(),
        ]);
    if status != Status::Enabled {
        return surface;
    }
    let top = top.blend(hover);
    let bottom = bottom.blend(hover);
    surface
        .hover(|s| s.bg(gradient(top, bottom)))
        .active(|s| s.bg(gradient(top.blend(hover), bottom.blend(hover))))
}

impl Controls {
    /// A button surface with no click handler, for custom triggers and dismiss actions.
    pub fn button_face(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        kind: ButtonKind,
    ) -> Stateful<Div> {
        self.button_content(id, label.into(), kind, None, None)
    }

    fn button_content(
        &self,
        id: impl Into<ElementId>,
        label: SharedString,
        kind: ButtonKind,
        before: Option<AnyElement>,
        after: Option<AnyElement>,
    ) -> Stateful<Div> {
        let face = self.button_row(id, label.clone(), kind);
        if self.status == Status::Busy {
            let d = self.button_size.metrics(&self.theme);
            let content = div()
                .flex()
                .items_center()
                .gap(px(d.gap))
                .invisible()
                .children(before)
                .child(label)
                .children(after);
            return face.relative().child(content).child(spinner(
                d.icon,
                kind.ink(self.theme),
                self.theme.motion_scale(),
            ));
        }
        face.children(before).child(label).children(after)
    }

    pub(crate) fn button_row(
        &self,
        id: impl Into<ElementId>,
        label: SharedString,
        kind: ButtonKind,
    ) -> Stateful<Div> {
        let face = div().id(id).aria_label(label);
        let face = sized(face, self.button_size.metrics(&self.theme));
        raised(face, &self.theme, kind, self.status)
    }

    /// A square button that shows only a symbol, before it is bound.
    pub(crate) fn symbol_button(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: ButtonKind,
        symbol: impl FnOnce(f32) -> AnyElement,
    ) -> Stateful<Div> {
        let d = self.button_size.metrics(&self.theme);
        let id = id.into();
        let face = div()
            .debug_selector(|| id.to_string())
            .id(id)
            .aria_label(label.into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(d.height))
            .rounded(px(d.radius));
        raised(face, &self.theme, kind, self.status).child(symbol(d.icon))
    }

    /// A standalone button with a stable ID. Pass a GPUI context listener to mutate the view.
    pub fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        kind: ButtonKind,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        choices::button(self.button_face(id, label, kind), self.status, on_click)
    }

    /// Place a decorative icon before the label. The label supplies the accessible name.
    pub fn button_with_icon(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        kind: ButtonKind,
        icon: impl IntoElement,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let face = self.button_content(id, label.into(), kind, Some(icon.into_any_element()), None);
        choices::button(face, self.status, on_click)
    }

    /// Place a decorative icon after the label. The label supplies the accessible name.
    pub fn button_with_trailing_icon(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        kind: ButtonKind,
        icon: impl IntoElement,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let face = self.button_content(id, label.into(), kind, None, Some(icon.into_any_element()));
        choices::button(face, self.status, on_click)
    }
}
