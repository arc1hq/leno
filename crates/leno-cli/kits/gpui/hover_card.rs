// SPDX-License-Identifier: MIT-0

//! Details beside a link or an avatar. Store one [`Model`] per view and share
//! it across the view's triggers.

use gpui::{Anchor, App, Div, SharedString, StyleRefinement, Window, div, prelude::*, px};
pub use leno_gpui::hover_card::HoverCard as Model;
use leno_gpui::{Reason, hover_card::Surface};

use super::{
    popup::surface,
    style::{Theme, restyle},
    theme::MOTION,
};

/// A card that opens once the pointer rests on its trigger, or on keyboard
/// focus. It stays open on the way to it and over it, and may hold links.
#[must_use]
pub struct HoverCard {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    side: Anchor,
    disabled: bool,
    card_style: StyleRefinement,
}

impl HoverCard {
    /// `key` must be unique among the model's triggers. `name` names the card.
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            side: Anchor::BottomCenter,
            disabled: false,
            card_style: StyleRefinement::default(),
        }
    }

    /// The preferred edge. The card flips when it does not fit there.
    pub fn side(mut self, side: Anchor) -> Self {
        self.side = side;
        self
    }

    /// Keep the card closed. Disable the control itself separately.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle the card, such as its width.
    pub fn style_card(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.card_style = style(self.card_style);
        self
    }

    /// Wrap the trigger without changing its layout, and draw its card while
    /// the model shows this key.
    pub fn build(
        self,
        trigger: impl IntoElement,
        content: impl IntoElement,
        model: &Model,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        if self.disabled {
            if model.shows(&self.key) {
                model.close(Reason::Imperative, window, cx);
            }
            return Model::bare(trigger);
        }
        let m = self.theme.metrics.hover_card;
        let t = self.theme;
        let (key, id) = (self.key.clone(), model.id());
        model.render(
            key,
            trigger,
            |window| {
                let room = model.available_size(self.side, px(m.gap), window);
                let card = surface(div(), &t)
                    .id(id.clone())
                    .debug_selector(|| id.to_string())
                    .aria_label(self.name)
                    .w(px(m.width))
                    .max_w(room.width)
                    .max_h(room.height)
                    .p(px(m.padding))
                    .overflow_y_scroll();
                let card = restyle(card, &self.card_style).child(content);
                Surface::new(card).placement(self.side, px(m.gap)).motion(
                    MOTION.overlay.seconds * t.motion_scale(),
                    MOTION.exit.seconds * t.motion_scale(),
                )
            },
            window,
            cx,
        )
    }
}
