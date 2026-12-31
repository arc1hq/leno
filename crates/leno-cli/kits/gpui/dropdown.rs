// SPDX-License-Identifier: MIT-0

//! A menu that opens from a button. Keep a [`Dropdown`] in the view and build a
//! fresh [`Menu`] on each render.

use gpui::{App, Div, SharedString, Window, prelude::*, px};
use leno_gpui::menu::Trigger;
pub use leno_gpui::menu::{Dropdown, Kind, Row, Selection};

use super::{
    button::ButtonKind,
    controls::Controls,
    list_row::{Mark, mark, text},
    menu_row::{Details, panel, row_details, row_leading},
    popup::entrance,
    style::Theme,
    theme::Density,
};

#[must_use]
pub struct Menu {
    theme: Theme,
    label: SharedString,
    value: Option<SharedString>,
    details: Details,
    disabled: bool,
    width: Option<f32>,
}

impl Menu {
    pub fn new(theme: Theme, label: impl Into<SharedString>) -> Self {
        Self {
            theme,
            label: label.into(),
            value: None,
            details: Details::default(),
            disabled: false,
            width: None,
        }
    }

    /// Display the chosen value while retaining the menu name for accessibility.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    row_leading!("Draw a glyph beside the trigger text and each selectable row.");
    row_details!();

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the logical width of the trigger and each menu level.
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

    pub fn build(
        self,
        dropdown: &Dropdown,
        choose: impl Fn(&Selection, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = self.theme;
        let width = self.width.unwrap_or_else(|| t.sizes().menu_width);
        let name = self.value.as_ref().unwrap_or(&self.label);
        let label = self.value.as_ref().map_or_else(
            || self.label.clone(),
            |value| format!("{}, {value}", self.label).into(),
        );
        let element = Controls::new(t)
            .disabled(self.disabled)
            .button_row(dropdown.id(), label, ButtonKind::Trigger)
            .w(px(width))
            .when_some(self.details.leading.as_ref(), |el, leading| {
                el.child(leading(name))
            })
            .child(text(name.clone()))
            .child(mark(Mark::Down, t.muted, t.control().icon));
        dropdown.clone().with_entrance(entrance(&t)).bind(
            Trigger {
                element,
                disabled: self.disabled,
            },
            |_| panel(&t, width),
            |r, hot| self.details.face(&t, r, hot, dropdown.is_rtl()),
            choose,
            window,
            cx,
        )
    }
}
