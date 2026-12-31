// SPDX-License-Identifier: MIT-0

//! A menu for what is under the pointer. Store the [`Dropdown`] in your view.

use gpui::{App, Div, Focusable, SharedString, Stateful, Window, prelude::*, px};
use leno_gpui::menu::Trigger;
pub use leno_gpui::menu::{Dropdown, Row, Selection};

use super::{
    menu_row::{Details, panel, row_details, row_leading},
    popup::entrance,
    style::{Theme, halo},
    theme::Density,
};

/// Opens a menu over an area on a right click or a long press. The menu key and
/// Shift+F10 open it while the area, or anything in it, has focus.
#[must_use]
pub struct ContextMenu {
    theme: Theme,
    name: SharedString,
    details: Details,
    disabled: bool,
    width: Option<f32>,
    radius: Option<f32>,
}

impl ContextMenu {
    pub fn new(theme: Theme, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            name: name.into(),
            details: Details::default(),
            disabled: false,
            width: None,
            radius: None,
        }
    }

    row_leading!("Draw a glyph before the label of each selectable row.");
    row_details!();

    /// Leave the area without a menu. Its content keeps working.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the width of each menu level.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.));
        self
    }

    /// The corner radius of the area, for its focus ring.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// The area takes one Tab stop, so that the keyboard can open the menu.
    pub fn build(
        self,
        area: Stateful<Div>,
        dropdown: &Dropdown,
        choose: impl Fn(&Selection, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = self.theme;
        let width = self.width.unwrap_or_else(|| t.sizes().menu_width);
        let rtl = dropdown.is_rtl();
        let focused = !dropdown.is_open()
            && window.last_input_was_keyboard()
            && dropdown.focus_handle(cx).is_focused(window);
        let area = dropdown.clone().with_entrance(entrance(&t)).bind_area(
            Trigger {
                element: area.aria_label(self.name),
                disabled: self.disabled,
            },
            |_| panel(&t, width),
            |row, hot| self.details.face(&t, row, hot, rtl),
            choose,
            window,
            cx,
        );
        let radius = self.radius.unwrap_or_else(|| t.control().radius);
        area.when(focused && !self.disabled, |el| el.child(halo(&t, radius)))
            .rounded(px(radius))
    }
}
