// SPDX-License-Identifier: MIT-0

//! Suggestions that open at the caret after `@`, `/` or another trigger.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, Entity, SharedString, Window, div, prelude::*, px, relative, size,
};
pub use leno_gpui::trigger_menu::{
    Boundary, Event, Match, Matching, Row, Rule, TriggerMenu as Model,
};
use leno_gpui::trigger_menu::{Choice, Popup};

use super::{
    list_row::{option, option_row},
    menu_row::panel,
    options::{Below, Options, list_options},
    popup::GAP,
    style::{Theme, restyle, typography},
    theme::{Density, SPACE, TYPE},
};

type Icon = Rc<dyn Fn() -> AnyElement>;

/// A suggestion and what its row shows. Keywords match a query without being drawn.
#[must_use]
#[derive(Clone)]
pub struct Item {
    key: String,
    label: SharedString,
    keywords: Option<SharedString>,
    description: SharedString,
    icon: Option<Icon>,
    group: Option<usize>,
    enabled: bool,
}

impl Item {
    /// Every key is unique among the items of one trigger.
    pub fn new(key: impl Into<String>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            keywords: None,
            description: SharedString::default(),
            icon: None,
            group: None,
            enabled: true,
        }
    }

    pub fn keywords(mut self, words: impl Into<SharedString>) -> Self {
        self.keywords = Some(words.into());
        self
    }

    /// Short text at the end of the row.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = text.into();
        self
    }

    /// Draw a glyph or avatar before the label. It inherits the muted text color.
    pub fn icon<E: IntoElement>(mut self, draw: impl Fn() -> E + 'static) -> Self {
        self.icon = Some(Rc::new(move || draw().into_any_element()));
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

    fn row(&self) -> Row<'_, String> {
        Row::Item(leno_gpui::trigger_menu::Item {
            key: self.key.clone(),
            label: &self.label,
            search: self.keywords.as_deref(),
            enabled: self.enabled,
            group: self.group,
        })
    }
}

fn rows(items: &[Item]) -> Vec<Row<'_, String>> {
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

/// Create the model with the editor of an `Input`, a `Textarea` or a `TokenInput`,
/// keep both in the view and subscribe to its [`Event`].
#[must_use]
pub struct TriggerMenu {
    key: SharedString,
    name: SharedString,
    options: Options,
    density: Option<Density>,
    width: Option<f32>,
}

impl TriggerMenu {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            options: Options::named("No matches"),
            density: None,
            width: None,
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

    /// Set the width of the list in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.));
        self
    }

    /// Render this after the field. It takes no space there. Pass the items of the
    /// trigger in [`Model::active`], and none while there is none.
    pub fn build(
        self,
        theme: Theme,
        model: &Entity<Model>,
        items: &[Item],
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.density.unwrap_or(theme.density));
        let rows = rows(items);
        let bare = self.options.empty.is_empty();
        model.update(cx, |model, _| model.hide_when_empty(bare));
        Model::sync(model, &rows, window, cx);
        div().children(self.list(&t, model, items, rows.len(), window, cx))
    }

    fn list(
        &self,
        t: &Theme,
        model: &Entity<Model>,
        items: &[Item],
        rows: usize,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let state = model.read(cx);
        let (list, height) = (t.metrics.list, t.sizes().select_row);
        let every = (0..rows).fold(2. * list.padding, |sum, _| sum + height);
        let width = self.width.unwrap_or_else(|| t.sizes().select_width);
        let wanted = size(px(width), px(every.min(list.height)));
        let room = state.room(px(GAP), wanted, window, cx)?;
        let most = list.height.min(room.height.as_f32());
        let popup = Popup {
            id: &self.key,
            name: &self.name,
            groups: &self.options.groups,
            room,
            describe: &|key| {
                let item = items.iter().find(|item| item.key == key);
                item.map_or_else(SharedString::default, |item| item.description.clone())
            },
        };
        Model::popup(
            model,
            popup,
            |row| {
                self.options.face(t, row, |choice| {
                    let item = items.iter().find(|item| item.key == choice.key);
                    entry(t, choice, item)
                })
            },
            |base, view| {
                let base = restyle(base, &panel(t, room.width.as_f32()).style().clone());
                let below = if state.is_empty() {
                    Below::Empty
                } else {
                    Below::Nothing
                };
                self.options
                    .list(t, base, view, state.area(), most, below)
                    .into_any_element()
            },
            window,
            cx,
        )
    }
}

fn entry(t: &Theme, choice: Choice<'_>, item: Option<&Item>) -> Div {
    let line = option_row(t, t.sizes().select_row, SPACE.stack);
    let icon = item.and_then(|item| item.icon.as_ref());
    let line = line.when_some(icon, |line, draw| {
        line.child(div().flex_none().text_color(t.muted).child(draw()))
    });
    let label = choice.label.to_owned().into();
    let line = option(line, t, label, choice.lit, choice.enabled);
    let Some(text) = item.map(|item| item.description.clone()) else {
        return line;
    };
    if text.is_empty() {
        return line;
    }
    let detail = div()
        .min_w_0()
        .max_w(relative(0.6))
        .truncate()
        .text_color(t.muted)
        .child(text);
    line.child(typography(detail, TYPE.small))
}
