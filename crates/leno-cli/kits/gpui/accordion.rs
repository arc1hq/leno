// SPDX-License-Identifier: MIT-0

//! Rows that each show and hide a panel. Store a [`Model`] in the view.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, SharedString, Stateful, StyleRefinement, Window, prelude::*,
    px,
};
use leno_gpui::disclosure::Disclosures;
pub use leno_gpui::disclosure::{Effect, Input};

use super::{
    collapsible::{Row, Section, column, heading},
    style::Theme,
};

/// The open keys. `Model::single` keeps at most one open.
pub type Model = Disclosures<String>;

struct Item {
    key: SharedString,
    title: SharedString,
    content: AnyElement,
    enabled: bool,
}

/// A list of rows with a line between them.
#[must_use]
pub struct Accordion {
    row: Row,
    items: Vec<Item>,
    level: u8,
}

impl Accordion {
    pub fn new(theme: Theme) -> Self {
        Self {
            row: Row::new(&theme),
            items: Vec::new(),
            level: 3,
        }
    }

    pub fn item(
        self,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        self.item_enabled(key, title, content, true)
    }

    /// The first item for a key wins.
    pub fn item_enabled(
        mut self,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        content: impl IntoElement,
        enabled: bool,
    ) -> Self {
        let key = key.into();
        if !self.items.iter().any(|item| item.key == key) {
            self.items.push(Item {
                key,
                title: title.into(),
                content: content.into_any_element(),
                enabled,
            });
        }
        self
    }

    /// The heading level of the titles. The default is 3.
    pub fn level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.row.rtl = rtl;
        self
    }

    /// Restyle every row with a title and a chevron.
    pub fn style_trigger(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row.trigger_style = style(self.row.trigger_style);
        self
    }

    /// Restyle the box around each item's content. It slides with the content.
    pub fn style_panel(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row.panel_style = style(self.row.panel_style);
        self
    }

    /// The handler receives the pressed key. Pass it to `Model::on` with
    /// `Input::Toggle`.
    pub fn build(
        self,
        id: impl Into<ElementId>,
        model: &Model,
        send: impl Fn(&str, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let id = id.into();
        let send = Rc::new(send);
        let last = self.items.len().saturating_sub(1);
        let theme = self.row.theme;
        let mut rows = column(id.clone());
        for (at, item) in self.items.into_iter().enumerate() {
            let section = Section {
                id: (id.clone(), item.key.clone()).into(),
                title: item.title.clone(),
                open: model.is_open(item.key.as_ref()),
                disabled: !item.enabled,
            };
            let (send, key) = (send.clone(), item.key.clone());
            let press = move |_: &bool, window: &mut Window, cx: &mut App| send(&key, window, cx);
            let (trigger, panel) = self.row.draw(section, item.content, press, window, cx);
            rows = rows.child(
                column(item.key.into())
                    .when(at < last, |el| {
                        el.border_b(px(theme.metrics.separator))
                            .border_color(theme.border)
                    })
                    .child(heading(self.level, item.title, trigger))
                    .children(panel),
            );
        }
        rows
    }
}
