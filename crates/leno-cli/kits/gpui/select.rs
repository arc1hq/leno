// SPDX-License-Identifier: MIT-0

//! A controlled single-select field. Keep its model between renders.

use gpui::{App, Div, Focusable, SharedString, StyleRefinement, Window, div, prelude::*, px};
pub use leno_gpui::select::{Item, Select as Model};
use leno_gpui::{input::describe, select::Field};

use super::{
    field_box::Surface,
    list_row::{Mark, mark, option, option_row},
    menu_row::panel,
    popup::entrance,
    style::{Theme, restyle, typography},
    theme::{Density, SPACE},
};

#[must_use]
pub struct Select {
    theme: Theme,
    label: SharedString,
    placeholder: SharedString,
    width: Option<f32>,
    error: SharedString,
    disabled: bool,
    trigger_style: StyleRefinement,
    list_style: StyleRefinement,
    option_style: StyleRefinement,
}

impl Select {
    pub fn new(theme: Theme, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            theme,
            label: label.clone(),
            placeholder: label,
            width: None,
            error: SharedString::default(),
            disabled: false,
            trigger_style: StyleRefinement::default(),
            list_style: StyleRefinement::default(),
            option_style: StyleRefinement::default(),
        }
    }
    pub fn placeholder(mut self, value: impl Into<SharedString>) -> Self {
        self.placeholder = value.into();
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.));
        self
    }
    /// Draw the invalid state and describe it to assistive technology. A surrounding
    /// The `Field` around it shows the message. An empty message marks the select valid.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = message.into();
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Restyle the trigger.
    pub fn style_trigger(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.trigger_style = style(self.trigger_style);
        self
    }

    /// Restyle the popup list.
    pub fn style_list(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.list_style = style(self.list_style);
        self
    }

    /// Restyle every option.
    pub fn style_option(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.option_style = style(self.option_style);
        self
    }

    pub fn build(
        self,
        model: &Model,
        items: &[Item],
        selected: Option<&str>,
        choose: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = self.theme;
        let width = self.width.unwrap_or_else(|| t.sizes().select_width);
        let disabled = self.disabled || !items.iter().any(|i| i.enabled);
        let chosen = items.iter().find(|i| Some(i.key.as_str()) == selected);
        let icon = t.control().icon;
        let height = t.sizes().select_row;
        let surface = Surface {
            focused: model.focus_handle(cx).is_focused(window),
            invalid: !self.error.is_empty(),
            disabled,
        };
        let field = surface
            .build(&t, &self.trigger_style)
            .id(model.id())
            .aria_label(self.label)
            .when(surface.invalid, |el| {
                el.aria_description(describe("", false, &self.error, ""))
            })
            .w(px(width))
            .h(px(t.control().height))
            .pl(px(t.control().padding))
            .pr(px(SPACE.stack))
            .gap(px(SPACE.inline))
            .text_color(if chosen.is_some() { t.ink } else { t.muted })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(chosen.map_or(self.placeholder, |i| i.label.clone())),
            )
            .child(mark(Mark::Down, t.muted, icon));
        model.clone().with_entrance(entrance(&t)).bind(
            Field {
                trigger: restyle(typography(field, t.sizes().field), &self.trigger_style),
                items,
                selected,
                disabled,
                panel: restyle(panel(&t, width), &self.list_style)
                    .when(items.len() > 8, |list| list.h(px(8. * height + 8.))),
            },
            |item, hot, checked| {
                let line = option(
                    option_row(&t, height, SPACE.stack),
                    &t,
                    item.label.clone(),
                    hot,
                    item.enabled,
                );
                let line = restyle(line, &self.option_style);
                if checked {
                    line.child(mark(Mark::Check, t.accent, icon))
                } else {
                    line
                }
            },
            choose,
            window,
            cx,
        )
    }
}
