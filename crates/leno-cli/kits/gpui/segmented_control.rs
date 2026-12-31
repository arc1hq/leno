// SPDX-License-Identifier: MIT-0

//! One choice from a few, in a single row.

use gpui::{App, Div, ElementId, SharedString, Stateful, Window, div, prelude::*};
use leno_gpui::tabs::Group;

use super::{style::Theme, tabs::pills, theme::DISABLED};

/// Segments of equal width across its container.
#[must_use]
pub struct SegmentedControl {
    theme: Theme,
    id: ElementId,
    group: Group,
    rtl: bool,
    disabled: bool,
}

impl SegmentedControl {
    pub fn new(theme: Theme, id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            id: id.into(),
            group: Group::radios("options", name),
            rtl: false,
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
        self.rtl = rtl;
        self
    }

    /// A missing key leaves the control without a choice. Arrow keys move
    /// focus and the choice together.
    pub fn build(
        self,
        selected: &str,
        send: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let options = pills(
            self.group,
            &self.theme,
            selected,
            (self.rtl, self.disabled),
            move |key, window, cx| send(key, window, cx),
        );
        div()
            .id(self.id)
            .w_full()
            .min_w_0()
            .when(self.disabled, |el| el.opacity(DISABLED))
            .child(options)
    }
}
