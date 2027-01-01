// SPDX-License-Identifier: MIT-0

//! Buttons that run an action.

use super::controls::Controls;
use super::spinner::spinner;
use super::style::{Part, Theme, interactive, label, restyle};
use super::theme::{Density, SHADOW};
use leno_rune::button::{self, Status};
use rune::{Color, El, Icon, Shadow, Tx, el, icon, row};
use std::borrow::Borrow;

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
    pub ink: Color,
    pub fill: Color,
    pub top: Color,
    pub bottom: Color,
    pub edge: Color,
    pub highlight: Color,
    pub shadow: Color,
    pub hover: Color,
}

impl ButtonKind {
    pub const fn is_flat(self) -> bool {
        matches!(self, Self::Secondary | Self::Ghost | Self::Link)
    }

    /// Foreground for a label or icon, in the renderer's color space.
    pub fn ink(self, theme: impl Borrow<Theme>) -> Color {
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

/// Add the button's fill, edges and shadows without attaching interactions.
pub fn surface(base: El, theme: Theme, kind: ButtonKind) -> El {
    let colors = kind.colors(&theme);
    if kind.is_flat() {
        return base.fill(colors.fill);
    }
    let drop = SHADOW.button;
    if kind == ButtonKind::Primary {
        return base
            .fill(colors.fill)
            .gradient(colors.top, colors.bottom)
            .border(1.0, colors.edge)
            .box_shadow(Shadow {
                y: 1.0,
                inset: true,
                color: colors.highlight,
                ..Shadow::default()
            })
            .shadow(drop.y, drop.blur, colors.shadow);
    }
    base.gradient(colors.top, colors.bottom)
        .fill(colors.fill)
        .box_shadow(Shadow {
            y: drop.y,
            blur: drop.blur,
            spread: drop.spread,
            color: colors.shadow,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            spread: 1.0,
            color: colors.edge,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            inset: true,
            spread: 1.0,
            color: colors.highlight,
            ..Shadow::default()
        })
}

/// Style custom content before binding it to a Rune primitive. Pass the same
/// status to that primitive so busy and read-only controls remain focusable.
pub fn raised(base: El, theme: Theme, kind: ButtonKind, status: Status) -> El {
    let hover = kind.colors(&theme).hover;
    interactive(surface(base, theme, kind), theme.focus, status, Some(hover))
}

/// Build a text button whose binding belongs to another primitive, such as a
/// dialog close button. For standalone actions use [`Controls::button`].
pub fn button_face(
    theme: Theme,
    compact: bool,
    key: &str,
    name: &str,
    kind: ButtonKind,
    status: Status,
) -> El {
    Controls::new(theme)
        .compact(compact)
        .status(status)
        .button_face(key, name, kind)
}

#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Start(&'static Icon),
    End(&'static Icon),
}

impl<'a> Controls<'a> {
    /// Restyle button labels. Chain onto the returned element to restyle the button itself.
    #[must_use]
    pub fn style_label(mut self, style: Part<'a>) -> Self {
        self.label_style = Some(style);
        self
    }

    /// Restyle button icons.
    #[must_use]
    pub fn style_icon(mut self, style: Part<'a>) -> Self {
        self.icon_style = Some(style);
        self
    }

    pub(crate) fn button_row(&self, kind: ButtonKind) -> El {
        let d = self.button_size.metrics(&self.theme);
        let base = row()
            .center_y()
            .gap(d.gap)
            .h(d.height)
            .px(d.padding)
            .radius(d.radius);
        raised(base, self.theme, kind, self.status)
    }

    /// Style a text button for a host-supplied binding, such as a popup close action.
    pub fn button_face(&self, key: &str, name: &str, kind: ButtonKind) -> El {
        self.face(key, name, kind, None)
    }

    fn face(&self, key: &str, name: &str, kind: ButtonKind, glyph: Option<Glyph>) -> El {
        self.fill_face(self.button_row(kind), key, name, kind, glyph)
    }

    pub(crate) fn fill_face(
        &self,
        base: El,
        key: &str,
        name: &str,
        kind: ButtonKind,
        glyph: Option<Glyph>,
    ) -> El {
        let d = self.button_size.metrics(&self.theme);
        let ink = kind.ink(self.theme);
        let busy = self.status == Status::Busy;
        let content = if busy { Color::TRANSPARENT } else { ink };
        let mut base = base.key(key).label(name);
        let hide = |part: El| if busy { part.opacity(0.0) } else { part };
        let symbol = |glyph| {
            let glyph = icon(glyph, d.icon).color(content).a11y_hidden();
            hide(restyle(glyph, self.icon_style))
        };
        if let Some(Glyph::Start(glyph)) = glyph {
            base = base.child(symbol(glyph));
        }
        let caption = label(name, d.font, content).a11y_hidden();
        let mut caption = hide(restyle(caption, self.label_style));
        if kind == ButtonKind::Link && self.status == Status::Enabled {
            base = base.hover_group_pointer();
            caption = row().child(caption).child(
                el().absolute(0.0, d.font.line_height)
                    .w_full()
                    .h(1.0)
                    .group_fill(ink)
                    .a11y_hidden(),
            );
        }
        base = base.child(caption);
        if let Some(Glyph::End(glyph)) = glyph {
            base = base.child(symbol(glyph));
        }
        if busy {
            base = base.child(spinner(key, d.icon, ink, self.theme.motion_scale()));
        }
        base
    }

    /// A square button that shows only a symbol, before it is bound.
    pub(crate) fn symbol_button(
        &self,
        key: &str,
        name: &str,
        kind: ButtonKind,
        symbol: &'static Icon,
    ) -> El {
        let d = self.button_size.metrics(&self.theme);
        let symbol = icon(symbol, d.icon).color(kind.ink(self.theme));
        let base = row().size(d.height, d.height).center().radius(d.radius);
        raised(base, self.theme, kind, self.status)
            .key(key)
            .label(name)
            .child(restyle(symbol.a11y_hidden(), self.icon_style))
    }

    /// Bind an action to a labeled button.
    pub fn button<S: 'static>(
        &self,
        key: &str,
        name: &str,
        kind: ButtonKind,
        send: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        button::bind(self.button_face(key, name, kind), self.status, send)
    }

    /// Bind a labeled button with a decorative leading icon.
    pub fn button_with_icon<S: 'static>(
        &self,
        key: &str,
        name: &str,
        kind: ButtonKind,
        glyph: &'static Icon,
        send: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        button::bind(
            self.face(key, name, kind, Some(Glyph::Start(glyph))),
            self.status,
            send,
        )
    }

    /// Bind a labeled button with a decorative trailing icon.
    pub fn button_with_trailing_icon<S: 'static>(
        &self,
        key: &str,
        name: &str,
        kind: ButtonKind,
        glyph: &'static Icon,
        send: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        button::bind(
            self.face(key, name, kind, Some(Glyph::End(glyph))),
            self.status,
            send,
        )
    }
}

/// An unbound trigger row with the same focus and hover affordances as a menu.
pub fn trigger(theme: Theme, compact: bool, disabled: bool) -> El {
    trigger_row(&theme.with_density(Density::new(compact)), disabled)
}

pub(crate) fn trigger_row(theme: &Theme, disabled: bool) -> El {
    Controls::new(*theme)
        .disabled(disabled)
        .button_row(ButtonKind::Trigger)
}
