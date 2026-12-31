// SPDX-License-Identifier: MIT-0

//! One level of a menu and its rows.

use gpui::{AnyElement, Div, SharedString, div, prelude::*, px};
use leno_gpui::menu::{Kind, Row};

use super::{
    list_row::{Mark, mark, option, option_row, text},
    popup::surface,
    style::{Theme, typography},
    theme::{SPACE, TYPE},
};

/// The space around the rows of a menu.
pub(crate) const INSET: f32 = 4.;

pub(crate) fn panel(t: &Theme, width: f32) -> Div {
    surface(div().w(px(width)).p(px(INSET)), t)
}

type Leading = Box<dyn Fn(&str) -> AnyElement>;

/// What a menu draws in a row besides its label.
#[derive(Default)]
pub(crate) struct Details {
    pub leading: Option<Leading>,
    pub shortcuts: Vec<(SharedString, SharedString)>,
    pub danger: Vec<SharedString>,
}

impl Details {
    pub fn face(&self, t: &Theme, row: &Row, active: bool, rtl: bool) -> Div {
        if matches!(row.kind, Kind::Separator) {
            return div().h(px(1.)).w_full().bg(t.border).flex_none();
        }
        let line = option_row(t, t.sizes().menu_row, SPACE.inline)
            .when(rtl, |line| line.flex_row_reverse().text_right());
        if matches!(row.kind, Kind::Label) {
            return typography(
                line.text_color(t.muted)
                    .child(text(row.label.clone().into())),
                TYPE.small,
            );
        }
        let line = line.when_some(self.leading.as_ref(), |el, leading| {
            el.child(leading(&row.label))
        });
        let size = t.control().icon;
        let named = |name: &SharedString| name.as_ref() == row.label;
        let keys = self.shortcuts.iter().find(|(name, _)| named(name));
        let danger = self.danger.iter().any(named);
        option(line, t, row.label.clone().into(), active, row.enabled)
            .when(danger, |el| el.text_color(t.on_danger))
            .when(danger && active && row.enabled, |el| el.bg(t.error_soft))
            .when_some(keys, |el, (_, keys)| {
                let keys = div().flex_none().text_color(t.muted).child(keys.clone());
                el.child(typography(keys, TYPE.small))
            })
            .when(row.checked, |el| {
                el.child(mark(Mark::Check, t.accent, size))
            })
            .when(row.opens(), |el| {
                el.child(mark(Mark::Next { rtl }, t.muted, size))
            })
    }
}

/// The builder methods for the details of a row.
macro_rules! row_details {
    () => {
        /// Show the keys that run the row with this label. The app binds them.
        pub fn shortcut(
            mut self,
            label: impl Into<gpui::SharedString>,
            keys: impl Into<gpui::SharedString>,
        ) -> Self {
            self.details.shortcuts.push((label.into(), keys.into()));
            self
        }

        /// Draw the row with this label as one that destroys something.
        pub fn danger(mut self, label: impl Into<gpui::SharedString>) -> Self {
            self.details.danger.push(label.into());
            self
        }
    };
}
pub(crate) use row_details;

macro_rules! row_leading {
    ($doc:literal) => {
        #[doc = $doc]
        pub fn leading<E: gpui::IntoElement + 'static>(
            mut self,
            render: impl Fn(&str) -> E + 'static,
        ) -> Self {
            self.details.leading = Some(Box::new(move |label| {
                gpui::IntoElement::into_any_element(render(label))
            }));
            self
        }
    };
}
pub(crate) use row_leading;
