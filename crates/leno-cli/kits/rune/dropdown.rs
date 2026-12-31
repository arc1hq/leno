// SPDX-License-Identifier: MIT-0

//! A menu that opens from a button.

use super::button::trigger_row;
use super::list_row::caret;
use super::menu_row::{Details, panel, row_details};
use super::style::{Theme, label};
use super::theme::Density;
use leno_rune::Reason;
use rune::{Align, El, Side, Tx};

pub use leno_rune::dropdown::{Dropdown, Row};

/// Create the controller for [`Menu`]. The id also identifies its trigger.
pub fn dropdown(id: impl Into<String>, rows: Vec<Row>) -> Dropdown {
    Dropdown::new(id, rows).placement(Side::Bottom, Align::Start, 4.0)
}

/// A dropdown with a labelled trigger and optional checked value.
/// Keyboard navigation and nested menus live in the controller. For custom
/// checked state, use [`Dropdown::controlled`] and [`Dropdown::accept`].
#[must_use]
pub struct Menu<'a> {
    theme: Theme,
    name: &'a str,
    value: Option<&'a str>,
    details: Details<'a>,
    width: Option<f32>,
    disabled: bool,
}

impl<'a> Menu<'a> {
    /// `name` is the accessible menu name and the default trigger text.
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            value: None,
            details: Details::default(),
            width: None,
            disabled: false,
        }
    }

    /// Display this value on the trigger and include it in its accessible name.
    pub fn value(mut self, value: &'a str) -> Self {
        self.value = Some(value);
        self
    }

    /// Render a glyph for each selectable label and the trigger text.
    pub fn leading(mut self, render: &'a dyn Fn(&str) -> El) -> Self {
        self.details.leading = Some(render);
        self
    }

    row_details!();

    /// Give the trigger and each menu level the same width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.0));
        self
    }

    /// Use compact row and trigger metrics.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    /// Prevent the trigger from opening the menu.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Bind to application state. `choose` receives the full path of row indices.
    pub fn view<S: 'static>(
        self,
        menu: &Dropdown,
        get: impl Fn(&mut S) -> &mut Dropdown + Clone + 'static,
        choose: impl Fn(&mut S, &[usize], &mut Tx) + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let control = self.theme.control();
        let width = self.width.unwrap_or_else(|| t.sizes().menu_width);
        let name = self.value.unwrap_or(self.name);
        let mut button = trigger_row(&t, self.disabled).w(width);
        button = if self.value.is_some() {
            button.label(format!("{}, {name}", self.name))
        } else {
            button.label(name)
        };
        if let Some(render) = self.details.leading {
            button = button.child(render(name));
        }
        let button = button
            .child(
                label(name, control.font, t.ink)
                    .truncate()
                    .min_w(0.)
                    .grow(1.0),
            )
            .child(caret(&t, control.icon));
        if self.disabled && menu.is_open() {
            return button
                .key(menu.key())
                .role("button")
                .has_popup(rune::HasPopup::Menu)
                .expanded(false)
                .on_mount(move |state: &mut S, tx| get(state).close(Reason::Disabled, tx));
        }
        menu.view(
            button,
            |depth| panel(&t, self.name, width, menu, depth),
            |item, active| self.details.row(&t, item, active),
            get,
            choose,
        )
    }
}
