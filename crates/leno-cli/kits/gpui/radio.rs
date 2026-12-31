// SPDX-License-Identifier: MIT-0

//! A group of options that allows one choice.

use gpui::{App, Div, ElementId, SharedString, Stateful, Window, div, prelude::*, px};
use leno_gpui::tabs::{BoundGroup, Group};

use super::{
    choice::{indicator, mark},
    controls::Controls,
    style::Theme,
    theme::SPACE,
};

/// A labelled group with a single focus stop and selection following arrow keys.
#[must_use]
pub struct RadioGroup {
    group: Group,
    disabled: bool,
}

impl RadioGroup {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            group: Group::radios(id, name),
            disabled: false,
        }
    }

    pub fn option(self, key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.option_enabled(key, label, true)
    }

    pub fn option_enabled(
        mut self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        enabled: bool,
    ) -> Self {
        self.group = self.group.item(key, label, enabled);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.group = self.group.rtl(rtl);
        self
    }

    /// A missing key leaves the group unselected. Tab enters at the first enabled option.
    pub fn build(
        self,
        theme: Theme,
        selected: &str,
        send: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> BoundGroup {
        let controls = Controls::new(theme);
        let base = div().flex().flex_col().items_start().gap(px(SPACE.stack));
        self.group.disabled(self.disabled).bind(
            base,
            selected,
            |el, item, active| {
                controls
                    .disabled(self.disabled || !item.enabled)
                    .radio_face(el, item.label.clone(), active)
            },
            send,
        )
    }
}

impl Controls {
    fn radio_face(&self, el: Stateful<Div>, name: SharedString, selected: bool) -> Stateful<Div> {
        let t = &self.theme;
        let side = t.sizes().choice.dot;
        let ink = t.on_accent;
        let dot = indicator(t, selected, move |scale| {
            div().size(px(side * scale)).rounded_full().bg(ink)
        });
        let mark = mark(t, selected).rounded_full().child(dot);
        self.choice(el, name, mark)
    }
}
