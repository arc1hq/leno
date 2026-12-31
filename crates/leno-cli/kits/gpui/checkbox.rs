// SPDX-License-Identifier: MIT-0

//! A box for one setting, or for all of a group.

use gpui::{App, BoxShadow, Div, ElementId, SharedString, Stateful, Window, div, prelude::*, px};
use leno_gpui::choices;
pub use leno_gpui::choices::{CheckboxGroup, Checked};

use super::{
    choice::{indicator, mark, tick},
    controls::Controls,
};

impl Controls {
    /// Checkbox state can be a boolean or a tri-state value from a checkbox group.
    pub fn checkbox(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        value: impl Into<Checked>,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let checked = value.into();
        let side = t.sizes().choice.mark;
        let ink = t.on_accent;
        let active = checked != Checked::Off;
        let glyph = indicator(t, active, move |scale| {
            if checked == Checked::Mixed {
                div()
                    .w(px((side - 6.) * scale))
                    .h(px(2. * scale))
                    .rounded_full()
                    .bg(ink)
                    .into_any_element()
            } else {
                tick(ink, (side - 2.) * scale).into_any_element()
            }
        });
        let mark = mark(t, active)
            .rounded(px(t.radii.sm))
            .when(active, |el| {
                el.group_hover("leno-choice", |s| s.bg(t.accent_hover))
            })
            .shadow(vec![
                BoxShadow::new(px(0.), px(1.), t.choice_shadow).blur_radius(px(1.5)),
            ])
            .child(glyph);
        choices::checkbox(
            self.choice(div().id(id), name.into(), mark),
            checked,
            self.status,
            on_change,
        )
    }
}
