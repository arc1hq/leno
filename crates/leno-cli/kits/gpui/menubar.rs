// SPDX-License-Identifier: MIT-0

//! A bar of menus along the top of a window. Store a [`Model`] in the view.

use gpui::{App, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px};
use leno_gpui::menubar::{Item, Options};
pub use leno_gpui::menubar::{Menubar as Model, Row, Selection};

use super::{
    bar,
    menu_row::{Details, INSET, panel, row_details, row_leading},
    popup::{GAP, entrance},
    style::{Theme, halo, restyle, typography},
    theme::{DISABLED, Density, inner_radius},
};

/// Menus in one bar with a single Tab stop. Once one is open, the pointer and
/// the left and right arrows move to the others.
#[must_use]
pub struct Menubar {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    menus: Vec<(SharedString, Vec<Row>, bool)>,
    details: Details,
    rtl: bool,
    disabled: bool,
    width: Option<f32>,
    trigger_style: StyleRefinement,
}

impl Menubar {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            menus: Vec::new(),
            details: Details::default(),
            rtl: false,
            disabled: false,
            width: None,
            trigger_style: StyleRefinement::default(),
        }
    }

    /// Add a menu. Keep the checks of its rows in the view.
    pub fn menu(self, label: impl Into<SharedString>, rows: Vec<Row>) -> Self {
        self.menu_enabled(label, rows, true)
    }

    pub fn menu_enabled(
        mut self,
        label: impl Into<SharedString>,
        rows: Vec<Row>,
        enabled: bool,
    ) -> Self {
        self.menus.push((label.into(), rows, enabled));
        self
    }

    row_leading!("Draw a glyph before the label of each selectable row.");
    row_details!();

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the width of each menu level.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.));
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Restyle every trigger.
    pub fn style_trigger(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.trigger_style = style(self.trigger_style);
        self
    }

    /// The handler receives the index of the menu and the path through its rows.
    pub fn build(
        mut self,
        model: &Model,
        choose: impl Fn(&Selection, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = self.theme;
        let m = t.metrics.menubar;
        let radius = t.radii.lg;
        let items = std::mem::take(&mut self.menus);
        let items = items
            .into_iter()
            .enumerate()
            .map(|(at, (label, rows, on))| {
                let enabled = on && !self.disabled;
                Item {
                    trigger: self.trigger(model, at, label, enabled, window),
                    rows,
                    enabled,
                }
            });
        let items = items.collect();
        let row = div()
            .id(self.key.clone())
            .aria_label(self.name.clone())
            .flex()
            .flex_none()
            .self_start()
            .h(px(t.control().height))
            .p(px(m.inset))
            .gap(px(m.gap))
            .when(self.rtl, Styled::flex_row_reverse)
            .when(self.disabled, |el| el.opacity(DISABLED));
        let width = self.width.unwrap_or_else(|| t.sizes().menu_width);
        model.layout(Options {
            rtl: self.rtl,
            gap: m.inset + GAP,
            reach: INSET,
            entrance: entrance(&t),
        });
        model.bind(
            bar::well(row, &t, radius),
            items,
            (
                |_| panel(&t, width),
                |row: &Row, hot| self.details.face(&t, row, hot, self.rtl),
            ),
            choose,
            window,
            cx,
        )
    }

    fn trigger(
        &self,
        model: &Model,
        at: usize,
        label: SharedString,
        enabled: bool,
        window: &Window,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let m = t.metrics.menubar;
        let open = model.open() == Some(at);
        let radius = inner_radius(t.radii.lg, m.inset);
        let face = typography(div().id(at), t.control().font)
            .aria_label(label.clone())
            .relative()
            .h_full()
            .flex()
            .flex_none()
            .items_center()
            .px(px(m.padding))
            .rounded(px(radius))
            .text_color(t.ink)
            .whitespace_nowrap()
            .child(label);
        let face = if open {
            bar::key(face, t)
        } else if enabled {
            face.hover(|s| s.bg(t.item_highlight))
        } else if self.disabled {
            face
        } else {
            face.opacity(DISABLED)
        };
        restyle(face, &self.trigger_style).when(!open && model.is_focus_visible(at, window), |el| {
            el.child(halo(t, radius))
        })
    }
}
