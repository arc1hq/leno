// SPDX-License-Identifier: MIT-0

//! More about a link or person, shown beside it on hover and keyboard focus.
//! Store one [`Model`] per view and share it across the view's triggers. Call
//! `Model::poll` from Rune's poll hook, or cards never open.

use super::popup::{anchored_on, surface};
use super::style::{Part, Theme, restyle};
use rune::{Align, El, Side};

pub use leno_rune::hover_card::HoverCard as Model;

/// The card for one control. Keep what it holds available elsewhere too, since
/// touch does not open it.
#[must_use]
pub struct HoverCard<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    side: Side,
    disabled: bool,
    card: Option<Part<'a>>,
}

impl<'a> HoverCard<'a> {
    /// `key` is the control's own key and `name` is what assistive technology calls the card.
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            side: Side::Bottom,
            disabled: false,
            card: None,
        }
    }

    /// The preferred edge. The card flips when it does not fit there.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Keep the card closed. Disable the control itself separately.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle the card, such as its width.
    pub fn style_card(mut self, style: Part<'a>) -> Self {
        self.card = Some(style);
        self
    }

    /// Wrap the control without changing its layout, and mount the card while
    /// the model shows this key. `content` may hold links and buttons.
    pub fn build<S: 'static>(
        self,
        trigger: El,
        content: El,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    ) -> El {
        if self.disabled {
            return trigger;
        }
        let trigger = model.trigger(self.key, trigger, bind.clone());
        if !model.shows(self.key) {
            return trigger;
        }
        let m = self.theme.metrics.hover_card;
        let card = surface(self.theme)
            .w(m.width)
            .max_w_full()
            .padding(m.padding)
            .label(self.name);
        let card = anchored_on(
            restyle(card, self.card),
            model.id(),
            self.side,
            Align::Center,
            self.theme.motion_scale(),
        );
        trigger.child(model.surface(self.key, card, content, (self.side, m.gap), bind))
    }
}
