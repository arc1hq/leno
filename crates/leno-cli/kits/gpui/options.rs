// SPDX-License-Identifier: MIT-0

//! Rows, headings and the messages of a list of options.

use std::rc::Rc;

use gpui::{Div, Role, SharedString, Stateful, StyleRefinement, div, prelude::*, px};
use leno_gpui::{
    async_options::{News, Notice, RETRY, announcement},
    listbox::{Choice, Face},
    scroll_area::ScrollArea,
};

use super::{
    list_row::{Mark, mark, option, option_row},
    scroll_area,
    spinner::Spinner,
    style::{Theme, restyle, typography},
    theme::SPACE,
};

#[derive(Default)]
pub(crate) struct Options {
    pub groups: Vec<SharedString>,
    pub empty: SharedString,
    /// Space above and below the empty text.
    pub gap: f32,
    pub list_style: StyleRefinement,
    pub option_style: StyleRefinement,
    pub words: Words,
}

/// What a list that loads its options says.
pub(crate) struct Words {
    pub loading: SharedString,
    pub failed: SharedString,
    pub retry: SharedString,
    pub results: Rc<dyn Fn(usize) -> SharedString>,
}

impl Default for Words {
    fn default() -> Self {
        Self {
            loading: "Loading".into(),
            failed: "Could not load".into(),
            retry: "Try again".into(),
            results: Rc::new(|count| match count {
                0 => "No results".into(),
                1 => "1 result".into(),
                _ => format!("{count} results").into(),
            }),
        }
    }
}

/// What a list shows in place of options or after them.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Below {
    Nothing,
    Empty,
    /// Keep the room of a message, because an answer is about to come.
    Pending,
    Loading,
}

impl Below {
    pub fn of(empty: bool, notice: Notice, loads: bool) -> Self {
        match notice {
            Notice::LoadingMore => Self::Loading,
            Notice::Loading if empty => Self::Loading,
            Notice::None if empty && loads => Self::Pending,
            Notice::None
            | Notice::Loading
            | Notice::Empty
            | Notice::Failed
            | Notice::FailedMore => {
                if empty {
                    Self::Empty
                } else {
                    Self::Nothing
                }
            }
        }
    }
}

impl Options {
    pub fn named(empty: &'static str) -> Self {
        Self {
            empty: empty.into(),
            ..Self::default()
        }
    }

    pub fn name(&mut self, groups: &[&str]) {
        self.groups = groups.iter().map(|&name| name.to_owned().into()).collect();
    }

    /// The name of the option that loads a failed list again.
    pub fn retry(&self) -> String {
        format!("{}. {}", self.words.failed, self.words.retry)
    }

    /// Announce what happened to a list that loads its options.
    pub fn voice(&self, news: Option<(u64, News)>) -> Option<impl IntoElement + use<>> {
        let (number, news) = news?;
        let words = match news {
            News::Loading => self.words.loading.clone(),
            News::Results(count) => (self.words.results)(count),
            News::Empty if self.empty.is_empty() => (self.words.results)(0),
            News::Empty => self.empty.clone(),
            News::Failed => self.words.failed.clone(),
        };
        (!words.is_empty()).then(|| announcement(number, words))
    }

    /// Draw one row. `draw` fills in the options.
    pub fn face(&self, t: &Theme, row: Face<'_>, draw: impl Fn(Choice<'_>) -> Div) -> Div {
        match row {
            Face::Option(choice) if choice.key == RETRY => {
                let line = option_row(t, t.sizes().select_row, SPACE.stack);
                let line = option(line, t, self.words.failed.clone(), choice.lit, true);
                let line = line.text_color(t.muted).child(
                    div()
                        .flex_none()
                        .text_color(t.ink)
                        .child(self.words.retry.clone()),
                );
                restyle(line, &self.option_style)
            }
            Face::Option(choice) => restyle(draw(choice), &self.option_style),
            Face::Heading(name) => typography(
                option_row(t, t.sizes().select_row, SPACE.stack)
                    .text_color(t.muted)
                    .child(div().min_w_0().truncate().child(name.to_owned())),
                t.metrics.list.heading,
            ),
            Face::Separator => div()
                .w_full()
                .py(px(t.metrics.list.padding))
                .child(div().w_full().h(px(t.metrics.separator)).bg(t.border)),
        }
    }

    /// Put the view into the element around it, with its bars or a message.
    pub fn list(
        &self,
        t: &Theme,
        panel: Stateful<Div>,
        view: Stateful<Div>,
        area: &ScrollArea,
        height: f32,
        below: Below,
    ) -> Stateful<Div> {
        let view = view
            .min_h_0()
            .when(below == Below::Loading, |view| view.child(self.loading(t)));
        let panel = panel
            .relative()
            .flex()
            .flex_col()
            .max_h(px(height))
            .p(px(t.metrics.list.padding))
            .child(view);
        let panel = match below {
            Below::Empty => panel.children(self.message(t)),
            Below::Pending => panel.child(self.line(t)),
            Below::Nothing | Below::Loading => panel.child(scroll_area::bars(
                t,
                area,
                false,
                StyleRefinement::default(),
            )),
        };
        restyle(panel, &self.list_style)
    }

    fn message(&self, t: &Theme) -> Option<Stateful<Div>> {
        let text = Some(self.empty.clone()).filter(|text| !text.is_empty())?;
        let line = self
            .line(t)
            .id("empty")
            .debug_selector(|| "empty".into())
            .role(Role::Status)
            .aria_label(text.clone())
            .child(text);
        Some(line)
    }

    fn loading(&self, t: &Theme) -> Stateful<Div> {
        let text = self.words.loading.clone();
        self.line(t)
            .id("loading")
            .debug_selector(|| "loading".into())
            .role(Role::Status)
            .aria_label(text.clone())
            .gap(px(SPACE.inline))
            .child(Spinner::new(*t).build("spinner"))
            .child(text)
    }

    fn line(&self, t: &Theme) -> Div {
        let line = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .min_h(px(t.sizes().select_row))
            .py(px(self.gap))
            .text_center()
            .text_color(t.muted);
        typography(line, t.metrics.list.empty)
    }
}

/// An option of a field's list, with a check mark once it is chosen.
pub(crate) fn choice(t: &Theme, row: Choice<'_>) -> Div {
    let label = row.label.to_owned().into();
    let line = option_row(t, t.sizes().select_row, SPACE.stack);
    let line = option(line, t, label, row.lit, row.enabled);
    if row.chosen {
        line.child(mark(Mark::Check, t.accent, t.control().icon))
    } else {
        line
    }
}

/// Builder options for the rows and the panel around them.
macro_rules! list_options {
    () => {
        /// Name the groups that `Row::Label` refers to by index.
        pub fn groups(mut self, names: &[&str]) -> Self {
            self.options.name(names);
            self
        }

        /// Shown when there is no option.
        pub fn empty(mut self, text: impl Into<gpui::SharedString>) -> Self {
            self.options.empty = text.into();
            self
        }

        /// Restyle the panel around the options.
        pub fn style_list(
            mut self,
            style: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
        ) -> Self {
            self.options.list_style = style(self.options.list_style);
            self
        }

        /// Restyle every option.
        pub fn style_option(
            mut self,
            style: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
        ) -> Self {
            self.options.option_style = style(self.options.option_style);
            self
        }
    };
}
pub(crate) use list_options;

/// Builder options for what a field says while its options load.
macro_rules! loading_options {
    () => {
        /// Shown and announced while options take a while to load.
        pub fn loading(mut self, text: impl Into<gpui::SharedString>) -> Self {
            self.options.words.loading = text.into();
            self
        }

        /// Shown once options could not load, and the words to load them again.
        pub fn failed(
            mut self,
            text: impl Into<gpui::SharedString>,
            retry: impl Into<gpui::SharedString>,
        ) -> Self {
            self.options.words.failed = text.into();
            self.options.words.retry = retry.into();
            self
        }

        /// Announces how many options a search found.
        pub fn results(mut self, text: impl Fn(usize) -> gpui::SharedString + 'static) -> Self {
            self.options.words.results = std::rc::Rc::new(text);
            self
        }
    };
}
pub(crate) use loading_options;
