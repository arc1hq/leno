// SPDX-License-Identifier: MIT-0

//! A short hint beside a control. Store one [`Model`] per view and share it
//! across the view's controls, so moving between them opens the next hint at
//! once.

use gpui::{Anchor, App, BoxShadow, Div, SharedString, Window, div, prelude::*, px};
pub use leno_gpui::tooltip::Tooltip as Model;
use leno_gpui::tooltip::{Surface, describe};

use super::{
    style::{Theme, ring, typography},
    theme::{MOTION, SHADOW, SPACE},
};

/// Opacity of the shortcut against the hint's text color.
pub(crate) const SHORTCUT: f32 = 0.7;

/// The hint for one control.
#[must_use]
pub struct Tooltip {
    theme: Theme,
    key: SharedString,
    text: SharedString,
    shortcut: Option<SharedString>,
    side: Anchor,
}

impl Tooltip {
    /// `key` must be unique among the model's controls. The text
    /// replaces a button's accessible description, so name an icon button
    /// separately.
    pub fn new(theme: Theme, key: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            text: text.into(),
            shortcut: None,
            side: Anchor::TopCenter,
        }
    }

    /// The preferred edge. The bubble flips when it does not fit there.
    pub fn side(mut self, side: Anchor) -> Self {
        self.side = side;
        self
    }

    /// Show a key combination after the text.
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// Wrap the control without changing its layout, and draw its bubble
    /// while the model shows this key.
    pub fn build(
        self,
        control: impl IntoElement,
        model: &Model,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let description = match &self.shortcut {
            Some(keys) => format!("{} {keys}", self.text).into(),
            None => self.text.clone(),
        };
        let control = describe(control, description.clone());
        let id = model.id();
        model.render(
            self.key.clone(),
            control,
            |_| self.surface(&id, description),
            window,
            cx,
        )
    }

    fn surface(self, id: &SharedString, name: SharedString) -> Surface {
        let m = self.theme.metrics.tooltip;
        let t = &self.theme;
        let far = SHADOW.popup_far;
        let body = typography(div(), m.font)
            .id(id.clone())
            .debug_selector(|| id.to_string())
            .aria_label(name)
            .flex()
            .max_w(px(m.max_width))
            .px(px(m.padding_x))
            .py(px(m.padding_y))
            .gap(px(SPACE.inline))
            .whitespace_normal()
            .bg(t.tooltip)
            .text_color(t.on_tooltip)
            .rounded(px(t.radii.md))
            .shadow(vec![
                BoxShadow::new(px(0.), px(far.y), t.popup_far)
                    .blur_radius(px(far.blur))
                    .spread_radius(px(far.spread)),
                ring(t.popup_edge, 1.),
            ])
            .child(div().min_w_0().child(self.text))
            .when_some(self.shortcut, |body, keys| {
                body.child(
                    div()
                        .flex_none()
                        .text_color(t.on_tooltip.opacity(SHORTCUT))
                        .child(keys),
                )
            });
        Surface::new(body).placement(self.side, px(m.gap)).motion(
            MOTION.overlay.seconds * t.motion_scale(),
            MOTION.exit.seconds * t.motion_scale(),
        )
    }
}
