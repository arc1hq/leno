// SPDX-License-Identifier: MIT-0

//! A setting that is on or off.

use gpui::{
    AnimationExt, App, BoxShadow, Div, ElementId, SharedString, Stateful, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use leno_gpui::choices;

use super::{choice::control_motion, controls::Controls, style::ring, theme::SPACE};

impl Controls {
    /// Toggle a binary setting. Hover feedback is confined to the track.
    pub fn switch(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        on: bool,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let d = t.sizes().choice;
        let (width, height) = (d.track_width, d.track_height);
        let fill = if on { t.on_accent } else { t.thumb };
        let thumb = div()
            .absolute()
            .top(px(1.))
            .size(px(height - 2.))
            .rounded_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(fill, 0.),
                linear_color_stop(fill.blend(t.thumb_shade), 1.),
            ))
            .shadow(vec![
                ring(t.thumb_ring, 0.5),
                BoxShadow::new(px(0.), px(1.), t.thumb_shadow).blur_radius(px(1.)),
            ])
            .with_spring("thumb", control_motion(t, on), move |el, amount| {
                el.left(px(1. + (width - height) * amount))
            });
        let track = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .bg(if on { t.accent } else { t.well })
            .group_hover("leno-choice", |s| {
                s.bg(if on { t.accent_hover } else { t.well_hover })
            })
            .child(thumb);
        let element = self
            .choice(div().id(id), name.into(), track)
            .gap(px(SPACE.stack));
        choices::switch(element, on, self.status, on_change)
    }
}
