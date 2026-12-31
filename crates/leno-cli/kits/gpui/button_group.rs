// SPDX-License-Identifier: MIT-0

//! Buttons joined in one row.

use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px};
use leno_gpui::choices::{self, Status};

use super::{
    controls::Controls,
    style::ring,
    theme::{DISABLED, FOCUS},
};

impl Controls {
    /// Join keyed buttons in visual order. Each button owns its status and Tab stop.
    /// Disabling the group blocks its members even if built with enabled controls.
    pub fn button_group(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        buttons: impl IntoIterator<Item = Stateful<Div>>,
    ) -> Stateful<Div> {
        let mut row = div()
            .id(id)
            .aria_label(label)
            .flex()
            .items_center()
            .self_start();
        let mut buttons = buttons.into_iter().enumerate().peekable();
        while let Some((index, button)) = buttons.next() {
            if index > 0 {
                row = row.child(
                    div()
                        .flex_none()
                        .self_stretch()
                        .w(px(1.))
                        .bg(self.theme.key_edge),
                );
            }
            let button = button
                .when(self.status == Status::Disabled, |b| {
                    b.tab_stop(false)
                        .aria_description("Disabled")
                        .opacity(DISABLED)
                })
                .when(index > 0, |b| b.rounded_l(px(0.)).border_l_0())
                .when(buttons.peek().is_some(), |b| {
                    b.rounded_r(px(0.)).border_r_0()
                })
                .focus_visible(|s| s.shadow(vec![ring(self.theme.focus, FOCUS.width).inset()]));
            row = row.child(button);
        }
        if self.status == Status::Disabled {
            choices::disabled_group(row)
        } else {
            choices::button_group(row)
        }
    }
}
