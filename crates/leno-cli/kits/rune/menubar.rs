// SPDX-License-Identifier: MIT-0

//! A bar of menus along the top of a window. Store a [`Model`] in your state.

use super::bar;
use super::list_row::LIST_GAP;
use super::menu_row::{Details, INSET, panel, row_details};
use super::style::{Part, Theme, disable_if, label, restyle};
use super::theme::{DISABLED, Density, FOCUS, inner_radius};
use leno_rune::{dropdown::Dropdown, menubar::Item};
use rune::{Cursor, El, Tx, row};

pub use leno_rune::menubar::{Menubar as Model, Row};

/// Menus in one bar with a single Tab stop. Once one is open, the pointer and
/// the left and right arrows move to the others.
#[must_use]
pub struct Menubar<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    menus: Vec<(&'a str, Vec<Row>, bool)>,
    details: Details<'a>,
    width: Option<f32>,
    disabled: bool,
    trigger: Option<Part<'a>>,
}

impl<'a> Menubar<'a> {
    /// `key` identifies the bar and `name` is what assistive technology calls the bar.
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            menus: Vec::new(),
            details: Details::default(),
            width: None,
            disabled: false,
            trigger: None,
        }
    }

    /// Add a menu. Keep the checks of its rows in your state.
    pub fn menu(self, label: &'a str, rows: Vec<Row>) -> Self {
        self.menu_enabled(label, rows, true)
    }

    /// [`Self::menu`] that can be disabled. The arrow keys skip it then.
    pub fn menu_enabled(mut self, label: &'a str, rows: Vec<Row>, enabled: bool) -> Self {
        self.menus.push((label, rows, enabled));
        self
    }

    /// Render a glyph for each selectable label.
    pub fn leading(mut self, render: &'a dyn Fn(&str) -> El) -> Self {
        self.details.leading = Some(render);
        self
    }

    row_details!();

    /// Give each menu level this width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.0));
        self
    }

    /// Use the compact bar and rows.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    /// Disable every menu.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every trigger.
    pub fn style_trigger(mut self, style: Part<'a>) -> Self {
        self.trigger = Some(style);
        self
    }

    /// `choose` receives the index of the menu and the path of row indices in it.
    pub fn build<S: 'static>(
        mut self,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        choose: impl Fn(&mut S, usize, &[usize], &mut Tx) + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let m = t.metrics.menubar;
        let menus = std::mem::take(&mut self.menus);
        let items = menus
            .into_iter()
            .enumerate()
            .map(|(at, (name, rows, enabled))| {
                let on = enabled && !self.disabled;
                Item {
                    trigger: self.face(name, model.open() == Some(at), enabled),
                    rows,
                    enabled: on,
                }
            })
            .collect();
        let line = row()
            .label(self.name)
            .self_start()
            .h(t.control().height)
            .max_w_full()
            .padding(m.inset)
            .gap(m.gap)
            .radius(t.radii.lg);
        let width = self.width.unwrap_or_else(|| t.sizes().menu_width);
        let bar = model.view(
            bar::well(line, &t),
            items,
            (m.inset + LIST_GAP, INSET),
            (
                |menu: &Dropdown, depth| panel(&t, self.name, width, menu, depth),
                |item: &Row, active| self.details.row(&t, item, active),
            ),
            get,
            choose,
        );
        disable_if(bar.key(self.key), self.disabled)
    }

    fn face(&self, name: &str, open: bool, enabled: bool) -> El {
        let t = &self.theme;
        let m = t.metrics.menubar;
        let face = row()
            .center_y()
            .h_full()
            .px(m.padding)
            .radius(inner_radius(t.radii.lg, m.inset))
            .focus_ring(FOCUS.width, FOCUS.offset, t.focus)
            .cursor(Cursor::Default)
            .label(name)
            .child(label(name, t.control().font, t.ink).a11y_hidden());
        let face = if open {
            bar::key(face, t)
        } else if enabled {
            face.hover_fill(t.item_highlight)
        } else if self.disabled {
            face
        } else {
            face.opacity(DISABLED)
        };
        restyle(face, self.trigger)
    }
}
