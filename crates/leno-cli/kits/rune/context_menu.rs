// SPDX-License-Identifier: MIT-0

//! A menu for what is under the pointer. Store a [`Dropdown`] in your state.

use super::menu_row::{Details, panel, row_details};
use super::style::Theme;
use super::theme::{Density, FOCUS};
use leno_rune::Reason;
use rune::{El, Tx, col, el};

pub use leno_rune::dropdown::{Dropdown, Row};

/// Opens a menu over an area on a right click, or a long press by touch. The
/// menu key and Shift+F10 open it while the area, or anything in it, has focus.
#[must_use]
pub struct ContextMenu<'a> {
    theme: Theme,
    name: &'a str,
    details: Details<'a>,
    width: Option<f32>,
    disabled: bool,
}

impl<'a> ContextMenu<'a> {
    /// `name` is what assistive technology calls the area and its menu.
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            details: Details::default(),
            width: None,
            disabled: false,
        }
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

    /// Use compact rows.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    /// Leave the area without a menu. Its content keeps working.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The area takes one Tab stop, so that the keyboard can open the menu.
    /// `choose` receives the full path of row indices.
    pub fn build<S: 'static>(
        self,
        area: El,
        menu: &Dropdown,
        get: impl Fn(&mut S) -> &mut Dropdown + Clone + 'static,
        choose: impl Fn(&mut S, &[usize], &mut Tx) + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let area =
            area.role("group")
                .label(self.name)
                .focus_ring(FOCUS.width, FOCUS.offset, t.focus);
        if self.disabled {
            let area = col().child(area.key(menu.key()));
            let close = move |s: &mut S, tx: &mut Tx| get(s).close(Reason::Disabled, tx);
            return if menu.is_open() {
                area.child(el().absolute(0.0, 0.0).on_mount(close))
            } else {
                area
            };
        }
        let width = self.width.unwrap_or_else(|| t.sizes().menu_width);
        menu.context(
            area,
            |depth| panel(&t, self.name, width, menu, depth),
            |item, active| self.details.row(&t, item, active),
            get,
            choose,
        )
    }
}
