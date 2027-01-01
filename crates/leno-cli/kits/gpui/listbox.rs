// SPDX-License-Identifier: MIT-0

//! A list of options that stays in the page. Store a [`Model`] in the view. It
//! holds the choice.

use gpui::{App, Div, SharedString, Window, div, prelude::*, px};
use leno_gpui::listbox::Options as Bind;
pub use leno_gpui::listbox::{Item, Listbox as Model, Row};

use super::{
    options::{Below, Options, choice, list_options},
    style::{Theme, halo},
    theme::{DISABLED, Density},
};

/// A bordered list with one Tab stop. Arrow keys and typing move through it.
#[must_use]
pub struct Listbox {
    key: SharedString,
    name: SharedString,
    options: Options,
    density: Option<Density>,
    disabled: bool,
}

impl Listbox {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            options: Options::default(),
            density: None,
            disabled: false,
        }
    }

    list_options!();

    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Fill the width of the parent. The model has the new choice when
    /// `on_change` runs.
    pub fn build(
        self,
        theme: Theme,
        model: &Model,
        rows: &[Row<'_, String>],
        on_change: impl Fn(&[String], &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.density.unwrap_or(theme.density));
        let radius = t.radii.lg;
        let key = self.key.clone();
        let panel = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .w_full()
            .rounded(px(radius))
            .border_1()
            .border_color(t.border)
            .bg(t.surface)
            .when(self.disabled, |el| el.opacity(DISABLED));
        let (panel, view) = model.bind(
            panel,
            Bind {
                id: &self.key,
                name: &self.name,
                rows,
                groups: &self.options.groups,
                disabled: self.disabled,
            },
            |row| {
                self.options.face(&t, row, |mut row| {
                    // The box is dimmed as a whole.
                    row.enabled |= self.disabled;
                    choice(&t, row)
                })
            },
            on_change,
            window,
            cx,
        );
        let below = if rows.iter().any(|row| matches!(row, Row::Item(_))) {
            Below::Nothing
        } else {
            Below::Empty
        };
        let most = t.metrics.list.height;
        let panel = self
            .options
            .list(&t, panel, view, model.area(), most, below);
        let focused = model.is_focus_visible(window);
        div()
            .w_full()
            .child(panel.when(focused, |el| el.child(halo(&t, radius))))
    }
}
