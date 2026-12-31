// SPDX-License-Identifier: MIT-0

//! Controlled tabs. The selected panel changes immediately. The line or pill
//! follows the measured bounds of its trigger along the navigation axis.

use gpui::{
    App, BoxShadow, Div, ElementId, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use leno_gpui::tabs::{self, BoundGroup, Group, OptionItem};
pub use leno_gpui::tabs::{Activation, Orientation};

use super::{
    indicator,
    style::{Theme, ring, typography},
    theme::{DISABLED, Density, FOCUS, SPACE, inner_radius},
};

/// The active tab uses an underline or a raised selection on a track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabVariant {
    #[default]
    Line,
    Pill,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Layout {
    pub(crate) variant: TabVariant,
    pub(crate) orientation: Orientation,
    pub(crate) rtl: bool,
}

#[must_use]
pub struct Tabs {
    id: ElementId,
    group: Group,
    layout: Layout,
    activation: Activation,
    density: Option<Density>,
    disabled: bool,
}

impl Tabs {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            group: Group::tabs("list", name),
            layout: Layout::default(),
            activation: Activation::Automatic,
            density: None,
            disabled: false,
        }
    }

    pub fn tab(self, key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.tab_enabled(key, label, true)
    }

    /// Arrow keys can focus an unavailable tab for discovery without selecting it.
    pub fn tab_enabled(
        mut self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        enabled: bool,
    ) -> Self {
        self.group = self.group.item(key, label, enabled);
        self
    }

    pub fn variant(mut self, variant: TabVariant) -> Self {
        self.layout.variant = variant;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Vertical tabs place the strip at the inline start and use Up and Down.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.layout.orientation = orientation;
        self
    }

    pub fn activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.group = self.group.looping(looping);
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.layout.rtl = rtl;
        self.group = self.group.rtl(rtl);
        self
    }

    /// Block the strip and remove the panel's Tab stop. The caller controls
    /// the enabled state of any interactive children inside its own panel.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Mount one panel. A stale selection falls back to the first enabled key.
    /// An empty list or a list with no enabled items leaves the panel unmounted.
    pub fn build<P: IntoElement>(
        self,
        theme: Theme,
        selected: &str,
        panel: impl FnOnce(&str) -> P,
        send: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let theme = theme.with_density(self.density.unwrap_or(theme.density));
        let layout = self.layout;
        let vertical = layout.orientation == Orientation::Vertical;
        let root = div()
            .id(self.id)
            .flex()
            .w_full()
            .min_w_0()
            .gap(px(SPACE.card));
        let root = if vertical {
            root.items_center()
                .when(layout.rtl, Styled::flex_row_reverse)
        } else {
            root.flex_col()
        };
        let active = self.group.selected_index(selected);
        let body = active.map(|i| {
            let item = &self.group.items()[i];
            let base = div()
                .id((ElementId::from("panel"), item.key.clone()))
                .when_else(vertical, Styled::flex_1, Styled::w_full)
                .min_w_0()
                .rounded(px(theme.radii.md))
                .focus_visible(|s| {
                    s.shadow(vec![
                        ring(theme.focus, FOCUS.width + FOCUS.offset),
                        ring(theme.bg, FOCUS.offset),
                    ])
                })
                .child(panel(&item.key));
            if self.disabled {
                base.role(Role::TabPanel).aria_label(item.label.clone())
            } else {
                tabs::panel(base, item.label.clone())
            }
        });
        let mut list = strip(&theme, layout);
        if let Some(at) = active {
            list = indicator::attach(list, at, &self.group.items()[at].key, &theme, layout);
        }
        let strip = self
            .group
            .tab_navigation(layout.orientation, self.activation)
            .disabled(self.disabled)
            .bind(
                list,
                selected,
                |el, item, active| trigger(el, item, active, &theme, layout, self.disabled),
                send,
            );
        root.child(strip)
            .children(body)
            .when(self.disabled, |el| el.opacity(DISABLED))
    }
}

/// A radio group with the look of pill tabs.
pub(crate) fn pills(
    group: Group,
    theme: &Theme,
    selected: &str,
    (rtl, disabled): (bool, bool),
    send: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
) -> BoundGroup {
    let layout = Layout {
        variant: TabVariant::Pill,
        orientation: Orientation::Horizontal,
        rtl,
    };
    let mut list = strip(theme, layout);
    if let Some(at) = group.selected_index(selected) {
        list = indicator::attach(list, at, &group.items()[at].key, theme, layout);
    }
    group.rtl(rtl).disabled(disabled).bind(
        list,
        selected,
        |el, item, active| trigger(el, item, active, theme, layout, disabled),
        send,
    )
}

fn strip(theme: &Theme, layout: Layout) -> Div {
    let control = theme.control();
    let strip = div().relative().flex().min_w_0();
    let strip = match layout.orientation {
        Orientation::Horizontal => strip
            .w_full()
            .h(px(control.height))
            .when(layout.rtl, Styled::flex_row_reverse),
        Orientation::Vertical => strip.flex_col().flex_none().w(px(theme.sizes().tab_rail)),
    };
    match layout.variant {
        TabVariant::Pill => strip
            .p(px(SPACE.tight))
            .rounded(px(control.radius))
            .bg(theme.tab_track)
            .shadow(vec![
                BoxShadow::new(px(0.), px(1.), theme.tab_inset)
                    .blur_radius(px(1.5))
                    .inset(),
            ]),
        TabVariant::Line => {
            let line = strip.gap(px(4.)).border_color(theme.border);
            match layout.orientation {
                Orientation::Horizontal => line.border_b_1(),
                Orientation::Vertical if layout.rtl => line.border_l_1(),
                Orientation::Vertical => line.border_r_1(),
            }
        }
    }
}

fn trigger(
    el: Stateful<Div>,
    item: &OptionItem,
    active: bool,
    t: &Theme,
    layout: Layout,
    disabled: bool,
) -> Stateful<Div> {
    let d = t.control();
    let el = match layout.orientation {
        Orientation::Horizontal => el
            .h_full()
            .when(layout.variant == TabVariant::Pill, Styled::flex_1),
        Orientation::Vertical => el.w_full().flex_none().h(px(d.height)),
    };
    let el = match layout.variant {
        TabVariant::Pill => el
            .px(px(d.padding))
            .rounded(px(inner_radius(d.radius, SPACE.tight))),
        TabVariant::Line => el
            .px(px(if t.density == Density::Compact {
                SPACE.stack
            } else {
                SPACE.group
            }))
            .rounded(px(t.radii.sm)),
    };
    typography(el, d.font)
        .flex()
        .items_center()
        .justify_center()
        .min_w_0()
        .focus_visible(|s| {
            s.shadow(vec![
                ring(t.focus, FOCUS.width + FOCUS.offset),
                ring(t.bg, FOCUS.offset),
            ])
        })
        .text_color(if active { t.ink } else { t.muted })
        .when(!disabled && !item.enabled, |el| el.opacity(DISABLED))
        .when(!disabled && item.enabled, |el| {
            el.hover(|s| s.text_color(t.ink))
        })
        .child(div().min_w_0().truncate().child(item.label.clone()))
}
