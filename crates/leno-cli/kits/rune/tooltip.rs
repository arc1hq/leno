// SPDX-License-Identifier: MIT-0

//! A short hint beside a control. Store one [`Model`] per view and share it
//! across the view's controls, so moving between them opens the next hint at
//! once. Call `Model::poll` from Rune's poll hook to open on hover.

use super::popup::anchored_on;
use super::style::{Theme, label};
use super::theme::{SHADOW, SPACE};
use rune::{Align, El, Shadow, Side, row};

pub use leno_rune::tooltip::Tooltip as Model;

/// Opacity of the shortcut against the hint's text color.
const SHORTCUT: f32 = 0.7;

/// The hint for one control.
#[must_use]
pub struct Tooltip<'a> {
    theme: Theme,
    key: &'a str,
    text: &'a str,
    shortcut: Option<&'a str>,
    side: Side,
}

impl<'a> Tooltip<'a> {
    /// `key` is the control's own key. The text replaces the control's
    /// accessible description, so name an icon button separately.
    pub fn new(theme: Theme, key: &'a str, text: &'a str) -> Self {
        Self {
            theme,
            key,
            text,
            shortcut: None,
            side: Side::Top,
        }
    }

    /// The preferred edge. The bubble flips when it does not fit there.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Show a key combination after the text.
    pub fn shortcut(mut self, keys: &'a str) -> Self {
        self.shortcut = Some(keys);
        self
    }

    /// Wrap the control without changing its layout, and mount its bubble
    /// while the model shows this key.
    pub fn build<S: 'static>(
        self,
        control: El,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.tooltip;
        let description = match self.shortcut {
            Some(keys) => format!("{} {keys}", self.text),
            None => self.text.to_owned(),
        };
        let trigger = model.trigger(self.key, control.description(&description), bind.clone());
        if !model.shows(self.key) {
            return trigger;
        }
        let bubble = anchored_on(
            self.bubble().label(description),
            model.id(),
            self.side,
            Align::Center,
            self.theme.motion_scale(),
        );
        trigger.child(model.surface(self.key, bubble, (self.side, m.gap), bind))
    }

    fn bubble(&self) -> El {
        let m = self.theme.metrics.tooltip;
        let t = &self.theme;
        let far = SHADOW.popup_far;
        let line = |text, color| label(text, m.font, color).a11y_hidden();
        row()
            .max_w(m.max_width)
            .px(m.padding_x)
            .py(m.padding_y)
            .gap(SPACE.inline)
            .fill(t.tooltip)
            .radius(t.radii.md)
            .box_shadow(Shadow {
                y: far.y,
                blur: far.blur,
                spread: far.spread,
                color: t.popup_far,
                ..Shadow::default()
            })
            .box_shadow(Shadow {
                spread: 1.0,
                color: t.popup_edge,
                ..Shadow::default()
            })
            .child(line(self.text, t.on_tooltip).shrink().min_w(0.0).wrap())
            .children(
                self.shortcut
                    .map(|keys| line(keys, t.on_tooltip.alpha(SHORTCUT))),
            )
    }
}
