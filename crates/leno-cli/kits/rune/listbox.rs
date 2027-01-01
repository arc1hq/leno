// SPDX-License-Identifier: MIT-0

//! A list of options that stays in the page.

use super::options::{Loads, Options, frame, option};
use super::style::{Part, Theme, disable_if, restyle};
use super::theme::{Density, FOCUS};
use leno_rune::listbox::{self, Look};
use rune::{El, Tx, col};

pub use leno_rune::listbox::{Event, Item, Mode, Model, Row};

/// A bordered list with one Tab stop. Arrow keys and typing move through it.
#[must_use]
pub struct Listbox<'a> {
    key: &'a str,
    name: &'a str,
    options: Options<'a>,
    density: Option<Density>,
    disabled: bool,
    list_style: Option<Part<'a>>,
}

impl<'a> Listbox<'a> {
    /// Give the list a stable key and an accessible name. The list element uses
    /// `{key}-list`.
    pub fn new(key: &'a str, name: &'a str) -> Self {
        Self {
            key,
            name,
            options: Options::default(),
            density: None,
            disabled: false,
            list_style: None,
        }
    }

    /// Name the groups that [`Row::Label`] and [`Item::group`] refer to by index.
    pub fn groups(mut self, names: &'a [&'a str]) -> Self {
        self.options.groups = names;
        self
    }

    /// Show this text while there are no rows.
    pub fn empty(mut self, text: &'a str) -> Self {
        self.options.empty = text;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// Dim the list and ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle the box around the options.
    pub fn style_list(mut self, style: Part<'a>) -> Self {
        self.list_style = Some(style);
        self
    }

    /// Restyle every option.
    pub fn style_option(mut self, style: Part<'a>) -> Self {
        self.options.style = Some(style);
        self
    }

    /// Fill the available width. Pass every event to [`Model::on`] with the
    /// same key and rows.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        rows: &[Row<'_, String>],
        send: impl Fn(&mut S, Event<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = theme.with_density(self.density.unwrap_or(theme.density));
        let list = theme.metrics.list;
        let panel = col()
            .w_full()
            .radius(theme.radii.lg)
            .fill(theme.surface)
            .border(1.0, theme.border)
            .focus_ring_for(
                format!("{}-list", self.key),
                FOCUS.width,
                FOCUS.offset,
                theme.focus,
            );
        let bind = send.clone();
        let view = self.options.view(
            (self.key, &theme),
            model.area(),
            rows,
            Loads::default(),
            |item| {
                let active = model.highlight() == Some(&item.key);
                option(&theme, item, active, model.is_chosen(&item.key))
            },
            |line, item| {
                let look = Look {
                    lit: model.highlight() == Some(&item.key),
                    chosen: model.is_chosen(&item.key),
                };
                listbox::row(line, self.key, item, look, bind.clone())
            },
        );
        let view = listbox::leaves(view.label(self.name).no_focus_ring(), send.clone());
        let view = listbox::surface(view, self.key, model.mode(), model.highlight(), send);
        let panel = frame(panel, (self.key, &theme), model.area(), view, list.height);
        disable_if(restyle(panel, self.list_style), self.disabled)
    }
}
