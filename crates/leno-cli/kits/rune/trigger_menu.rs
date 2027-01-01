// SPDX-License-Identifier: MIT-0

//! Suggestions that open at the caret after `@`, `/` or another trigger.

use super::list_row::{LIST_GAP, option, option_row};
use super::options::{Loads, Options, frame};
use super::popup::{self, surface};
use super::style::{Part, Theme, label, restyle, text_style};
use super::theme::{Density, SPACE, TYPE};
use leno_rune::{listbox, trigger_menu};
use rune::{Align, El, Icon, Side, TextEdit, Tx, col, icon};

pub use leno_rune::trigger_menu::{
    Choice, Input, Matching, Model, Row,
    trigger::{Boundary, Match, Rule},
};

/// A suggestion and what its row shows. Keywords match a query without being drawn.
#[must_use]
#[derive(Clone, Debug)]
pub struct Item<'a> {
    key: String,
    label: &'a str,
    keywords: &'a str,
    description: &'a str,
    icon: Option<&'static Icon>,
    group: Option<usize>,
    enabled: bool,
}

impl<'a> Item<'a> {
    /// Every key is unique among the items of one trigger.
    pub fn new(key: impl Into<String>, label: &'a str) -> Self {
        Self {
            key: key.into(),
            label,
            keywords: "",
            description: "",
            icon: None,
            group: None,
            enabled: true,
        }
    }

    pub fn keywords(mut self, words: &'a str) -> Self {
        self.keywords = words;
        self
    }

    /// Short text at the end of the row.
    pub fn description(mut self, text: &'a str) -> Self {
        self.description = text;
        self
    }

    /// Draw a glyph before the label in the muted text color.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Items of one group follow each other under its heading.
    pub fn group(mut self, group: usize) -> Self {
        self.group = Some(group);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn row(&self) -> Row<'a, String> {
        Row::Item(listbox::Item {
            key: self.key.clone(),
            label: self.label,
            search: (!self.keywords.is_empty()).then_some(self.keywords),
            enabled: self.enabled,
            group: self.group,
        })
    }
}

/// The rows of these items for [`Model::on`], with a heading before each group.
pub fn rows<'a>(items: &[Item<'a>]) -> Vec<Row<'a, String>> {
    let mut rows = Vec::with_capacity(items.len());
    let mut group = None;
    for item in items {
        if item.group != group {
            rows.extend(item.group.map(Row::Label));
            group = item.group;
        }
        rows.push(item.row());
    }
    rows
}

/// Bind an `Input`, a `Textarea` or a `TokenInput` with [`TriggerMenu::field`], and
/// draw the list with [`TriggerMenu::build`].
#[must_use]
#[derive(Clone, Copy)]
pub struct TriggerMenu<'a> {
    key: &'a str,
    name: &'a str,
    options: Options<'a>,
    density: Option<Density>,
    width: Option<f32>,
    list_style: Option<Part<'a>>,
}

impl<'a> TriggerMenu<'a> {
    /// The list uses `{key}-list`. The key differs from that of the field.
    pub fn new(key: &'a str, name: &'a str) -> Self {
        Self {
            key,
            name,
            options: Options {
                empty: "No matches",
                ..Options::default()
            },
            density: None,
            width: None,
            list_style: None,
        }
    }

    /// Name the groups that [`Item::group`] refers to by index.
    pub fn groups(mut self, names: &'a [&'a str]) -> Self {
        self.options.groups = names;
        self
    }

    /// Show this text when nothing matches. The list hides if it is empty.
    pub fn empty(mut self, text: &'a str) -> Self {
        self.options.empty = text;
        self
    }

    /// Use the density of the field.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// Use the compact dimensions of a compact field.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Set the width of the list in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.0));
        self
    }

    /// Restyle the panel around the options.
    pub fn style_list(mut self, style: Part<'a>) -> Self {
        self.list_style = Some(style);
        self
    }

    /// Restyle every option.
    pub fn style_option(mut self, style: Part<'a>) -> Self {
        self.options.style = Some(style);
        self
    }

    fn is_drawn(&self, model: &Model, shown: &listbox::Filtered<'_, String>) -> bool {
        model.is_open() && !(shown.empty() && self.options.empty.is_empty())
    }

    /// What to pass to the `bind` option of the field. `edit` must return the
    /// field's editor and `get` the same model as `model`. Pass every input to
    /// [`Model::on`] with the same key and the [`rows`] of the same items, and what
    /// its choice writes to [`Model::insert`].
    pub fn field<S, E, G, F>(
        &self,
        model: &Model,
        items: &[Item<'_>],
        edit: E,
        get: G,
        send: F,
    ) -> impl Fn(El) -> El + use<S, E, G, F>
    where
        S: 'static,
        E: Fn(&mut S) -> &mut TextEdit + Clone + 'static,
        G: Fn(&mut S) -> &mut Model + Clone + 'static,
        F: Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    {
        let shown = model.shown(&rows(items));
        let (lit, drawn) = (model.highlight_in(&shown), self.is_drawn(model, &shown));
        let id = self.key.to_owned();
        move |editor| {
            let (edit, get, send) = (edit.clone(), get.clone(), send.clone());
            trigger_menu::field(editor, &id, lit.as_ref(), drawn, edit, get, send)
        }
    }

    /// Mount inside an overlay root, even while closed. `caret` is what
    /// `Cx::caret` returns for the key of the `field`.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        items: &[Item<'_>],
        (field, caret): (&str, Option<[f32; 4]>),
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = theme.with_density(self.density.unwrap_or(theme.density));
        let rows = rows(items);
        let shown = model.shown(&rows);
        let Some(caret) = caret.filter(|_| self.is_drawn(model, &shown)) else {
            return col();
        };
        let (id, lit) = (self.key, model.highlight_in(&shown));
        let panel = popup::anchored_on(
            surface(theme).w(self.width.unwrap_or_else(|| theme.sizes().select_width)),
            &format!("{id}-popup"),
            Side::Bottom,
            Align::Start,
            theme.motion_scale(),
        );
        let view = self.options.view(
            (id, &theme),
            model.area(),
            shown.rows(),
            Loads::default(),
            |row| {
                let item = items.iter().find(|item| item.key == row.key);
                entry(&theme, row, item, lit.as_ref() == Some(&row.key))
            },
            |line, row| {
                let lit = lit.as_ref() == Some(&row.key);
                trigger_menu::item(line, id, row, lit, get.clone(), send.clone())
            },
        );
        let view = trigger_menu::list(view.label(self.name), id);
        let height = theme.metrics.list.height;
        let panel = frame(panel, (id, &theme), model.area(), view, height);
        let panel = restyle(panel, self.list_style);
        let style = text_style(theme.sizes().field);
        let anchor = trigger_menu::anchor(caret, field, model, style);
        trigger_menu::popup(panel, id, field, anchor, LIST_GAP)
    }
}

fn entry(theme: &Theme, row: &listbox::Item<'_, String>, item: Option<&Item<'_>>, lit: bool) -> El {
    let line = option_row(theme, theme.sizes().select_row, SPACE.stack);
    let line = match item.and_then(|item| item.icon) {
        Some(glyph) => line.child(
            icon(glyph, theme.control().icon)
                .color(theme.muted)
                .a11y_hidden(),
        ),
        None => line,
    };
    let line = option(line, theme, row.label, row.enabled, lit);
    match item.map(|item| item.description) {
        Some(text) if !text.is_empty() => line
            .child(
                label(text, TYPE.small, theme.muted)
                    .min_w(0.0)
                    .max_w_frac(0.6)
                    .truncate()
                    .a11y_hidden(),
            )
            .description(text),
        Some(_) | None => line,
    }
}
