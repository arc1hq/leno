// SPDX-License-Identifier: MIT-0

//! Titled panels in one list. Store a [`Model`] in app state and pass each
//! pressed key to `Model::on` with [`Input::Toggle`].

use super::collapsible::Row;
use super::separator::Separator;
use super::style::{Part, Theme, spring};
use leno_rune::{Status, disclosure::Disclosures};
use rune::{El, Tx, col};

pub use leno_rune::disclosure::Input;

/// Which items are open. `Model::single()` closes one item when another opens.
pub type Model = Disclosures<String>;

struct Item<'a> {
    key: &'a str,
    title: &'a str,
    content: El,
    enabled: bool,
}

/// A list that fills its container's width.
#[must_use]
pub struct Accordion<'a> {
    row: Row<'a>,
    items: Vec<Item<'a>>,
}

impl<'a> Accordion<'a> {
    pub fn new(theme: Theme) -> Self {
        Self {
            row: Row {
                theme,
                level: Some(3),
                trigger_style: None,
                panel_style: None,
            },
            items: Vec::new(),
        }
    }

    /// Add an item. Its key must be unique in the view.
    pub fn item(self, key: &'a str, title: &'a str, content: El) -> Self {
        self.item_enabled(key, title, content, true)
    }

    /// A disabled item keeps its state and leaves the Tab order.
    pub fn item_enabled(
        mut self,
        key: &'a str,
        title: &'a str,
        content: El,
        enabled: bool,
    ) -> Self {
        self.items.push(Item {
            key,
            title,
            content,
            enabled,
        });
        self
    }

    /// The heading level of every title. The default is 3.
    pub fn level(mut self, level: u8) -> Self {
        self.row.level = Some(level);
        self
    }

    /// Restyle every row that opens a panel.
    pub fn style_trigger(mut self, style: Part<'a>) -> Self {
        self.row.trigger_style = Some(style);
        self
    }

    /// Restyle the box around each item's content.
    pub fn style_panel(mut self, style: Part<'a>) -> Self {
        self.row.panel_style = Some(style);
        self
    }

    /// The handler receives the pressed key.
    pub fn build<S: 'static>(
        self,
        key: &str,
        model: &Model,
        send: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = self.row.theme;
        let slide = spring(theme.metrics.disclosure.slide, theme.motion_scale());
        let mut list = col().key(key).w_full().motion(slide);
        for (at, item) in self.items.into_iter().enumerate() {
            if at > 0 {
                list = list.child(Separator::horizontal(theme).build().a11y_hidden());
            }
            let status = if item.enabled {
                Status::Enabled
            } else {
                Status::Disabled
            };
            let (pressed, send) = (item.key.to_owned(), send.clone());
            list = list.child(self.row.build(
                item.key,
                item.title,
                model.is_open(item.key),
                status,
                item.content,
                move |s: &mut S, _, tx| send(s, &pressed, tx),
            ));
        }
        list
    }
}
