// SPDX-License-Identifier: MIT-0

//! Rows, headings and the empty message of a list of options.

use gpui::{Div, Role, SharedString, Stateful, StyleRefinement, div, prelude::*, px};
use leno_gpui::{
    listbox::{Choice, Face},
    scroll_area::ScrollArea,
};

use super::{
    list_row::{Mark, mark, option, option_row},
    scroll_area,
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

    /// Draw one row. `draw` fills in the options.
    pub fn face(&self, t: &Theme, row: Face<'_>, draw: impl Fn(Choice<'_>) -> Div) -> Div {
        match row {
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

    /// Put the view into the element around it, with its bars or the empty message.
    pub fn list(
        &self,
        t: &Theme,
        panel: Stateful<Div>,
        view: Stateful<Div>,
        area: &ScrollArea,
        height: f32,
        empty: bool,
    ) -> Stateful<Div> {
        let panel = panel
            .relative()
            .flex()
            .flex_col()
            .max_h(px(height))
            .p(px(t.metrics.list.padding))
            .child(view.min_h_0());
        let panel = if empty {
            panel.children(self.message(t))
        } else {
            panel.child(scroll_area::bars(
                t,
                area,
                false,
                StyleRefinement::default(),
            ))
        };
        restyle(panel, &self.list_style)
    }

    fn message(&self, t: &Theme) -> Option<Stateful<Div>> {
        let text = Some(self.empty.clone()).filter(|text| !text.is_empty())?;
        let line = div()
            .id("empty")
            .debug_selector(|| "empty".into())
            .role(Role::Status)
            .aria_label(text.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .min_h(px(t.sizes().select_row))
            .py(px(self.gap))
            .text_center()
            .text_color(t.muted)
            .child(text);
        Some(typography(line, t.metrics.list.empty))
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
