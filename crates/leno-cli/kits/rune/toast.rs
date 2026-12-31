// SPDX-License-Identifier: MIT-0

//! Brief messages stacked in the bottom right corner. Store one [`Toasts`] in
//! app state, add messages from any handler and mount one [`Toaster`] per
//! window. Call `Toasts::poll` from Rune's poll hook, or toasts never close.

use super::button::ButtonKind;
use super::controls::{ButtonSize, Controls};
use super::icons;
use super::popup::elevated;
use super::spinner::arc;
use super::style::{Part, Theme, feedback, label, restyle, spring};
use super::theme::{self, SHADOW, SPACE};
use leno_rune::{
    Status, button,
    toast::{Placed, SWIPE},
};
use rune::{
    Anim, Curve, Easing, Effect, El, Spring, SpringPair, Transition, Tx, Vec2, col, el, icon, row,
};
use std::rc::Rc;

pub use leno_rune::toast::{Direction, Kind, Priority, Toast, Toasts};

const DECELERATE: Easing = Easing::cubic(0.32, 0.72, 0.0, 1.0);

type Action<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

/// Draws a [`Toasts`] stack above the rest of the window.
#[must_use]
pub struct Toaster<'a, S> {
    theme: Theme,
    lift: f32,
    directions: &'a [Direction],
    label: &'a str,
    close: &'a str,
    action: Option<Action<S>>,
    card_style: Option<Part<'a>>,
    title_style: Option<Part<'a>>,
    description_style: Option<Part<'a>>,
}

impl<'a, S: 'static> Toaster<'a, S> {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            lift: 0.0,
            directions: &SWIPE,
            label: "Notifications",
            close: "Close",
            action: None,
            card_style: None,
            title_style: None,
            description_style: None,
        }
    }

    /// Raise the stack, such as above a status bar.
    pub fn lift(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }

    /// The directions a swipe dismisses in. The default is down and right.
    pub fn swipe(mut self, directions: &'a [Direction]) -> Self {
        self.directions = directions;
        self
    }

    /// Name the region. The default is "Notifications".
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// Name each close button. The default is "Close".
    pub fn close_label(mut self, label: &'a str) -> Self {
        self.close = label;
        self
    }

    /// Run a toast's action, given its id. The toast stays open until you close it.
    pub fn on_action(mut self, act: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.action = Some(Rc::new(act));
        self
    }

    /// Restyle every card.
    pub fn style_card(mut self, style: Part<'a>) -> Self {
        self.card_style = Some(style);
        self
    }

    /// Restyle every title.
    pub fn style_title(mut self, style: Part<'a>) -> Self {
        self.title_style = Some(style);
        self
    }

    /// Restyle every description.
    pub fn style_description(mut self, style: Part<'a>) -> Self {
        self.description_style = Some(style);
        self
    }

    /// Mount this once in an `overlay::root`, after the window's other content.
    pub fn build(
        self,
        model: &Toasts,
        bind: impl Fn(&mut S) -> &mut Toasts + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.toast;
        if model.is_empty() {
            return el().absolute(0.0, 0.0).size(0.0, 0.0);
        }
        let (placed, extent) = model.placed(stack(m), m.estimate);
        let zone = el()
            .pin(Some(0.0), None, Some(0.0), Some(0.0))
            .h(extent)
            .motion(Spring::NONE)
            .role("none")
            .transition(Transition::none())
            .children(
                placed
                    .iter()
                    .map(|placed| self.place(model, placed, bind.clone())),
            );
        let column = el()
            .w_full()
            .max_w(m.width)
            .h(extent)
            .motion(Spring::NONE)
            .transition(Transition::none())
            .child(model.zone(zone, bind.clone()));
        let region = row()
            .pin(
                Some(m.inset),
                None,
                Some(m.inset),
                Some(m.inset + self.lift),
            )
            .justify_end()
            .label(self.label)
            .motion(Spring::NONE)
            .transition(Transition::none())
            .child(column);
        model.region(region, bind)
    }

    fn anim(&self, motion: theme::Spring) -> Spring {
        spring(motion, self.theme.motion_scale())
    }

    fn fade(&self) -> Anim {
        let m = self.theme.metrics.toast;
        match self.theme.motion_scale() {
            0.0 => Spring::NONE.into(),
            scale => Anim::new(Curve::tween(m.fade * scale, DECELERATE)),
        }
    }

    /// Move a card to its pose without laying out its content again.
    fn place(
        &self,
        model: &Toasts,
        placed: &Placed<'_>,
        bind: impl Fn(&mut S) -> &mut Toasts + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.toast;
        let pose = placed.pose;
        let stack = self.anim(m.stack);
        let dragged = el()
            .key("drag")
            .transition(Transition::none())
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .live_offset(model.offset(placed.id).smooth(self.anim(m.back)))
            .child(self.card(model, placed, bind));
        let arrival = if self.theme.motion_scale() == 0.0 {
            Transition::none()
        } else {
            Transition {
                insertion: Effect {
                    offset: Vec2::new(0.0, pose.height * m.travel),
                    ..Effect::IDENTITY
                },
                removal: Effect::opacity(0.0),
                springs: SpringPair::new(stack, stack),
                ..Transition::identity()
            }
        };
        el().key(format!("{}-frame", placed.id))
            .pin(Some(0.0), None, Some(0.0), Some(0.0))
            .h(0.0)
            .motion(Spring::NONE)
            .origin(0.5, 1.0)
            .offset(pose.x, pose.y)
            .offset_motion(stack)
            .scale(pose.scale)
            .scale_motion(stack)
            .opacity(pose.opacity)
            .opacity_motion(if placed.closing {
                self.fade()
            } else {
                stack.into()
            })
            .paint_order(placed.order)
            .transition(arrival)
            .child(dragged)
    }

    fn card(
        &self,
        model: &Toasts,
        placed: &Placed<'_>,
        bind: impl Fn(&mut S) -> &mut Toasts + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.toast;
        let pose = placed.pose;
        let stack = self.anim(m.stack);
        let body = self
            .content(model, placed, bind.clone())
            .transition(Transition::none())
            .instant_changes();
        let mut content = el()
            .key("content")
            .w_full()
            .transition(Transition::none())
            .motion(stack)
            // The card's own clip would cut its shadows.
            .clip_corners([self.theme.radii.xl; 4])
            .opacity(if pose.behind { 0.0 } else { 1.0 })
            .opacity_motion(self.fade())
            .child(model.body(placed.id, body));
        let mut card = elevated(&self.theme, SHADOW.modal_near, SHADOW.modal_far)
            .pin(Some(0.0), None, Some(0.0), Some(0.0))
            .motion(stack)
            .transition(Transition::none());
        card = restyle(card, self.card_style);
        if pose.behind {
            content = content.h(pose.height);
            card = card.h(pose.height);
        }
        card = card.child(content);
        if self.theme.motion_scale() > 0.0 {
            card = card.live_scale(model.pulse(placed.id).smooth(self.anim(m.pulse)));
        }
        model.card(placed, card, self.directions, bind)
    }

    fn content(
        &self,
        model: &Toasts,
        placed: &Placed<'_>,
        bind: impl Fn(&mut S) -> &mut Toasts + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.toast;
        let t = &self.theme;
        let toast = placed.toast;
        let line = |value: &str, font, color| label(value, font, color).wrap().w_full();
        let words =
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(SPACE.tight)
                .a11y_hidden()
                .child(restyle(
                    line(&toast.title, m.title, t.ink),
                    self.title_style,
                ))
                .children(toast.description.as_deref().map(|text| {
                    restyle(line(text, m.description, t.muted), self.description_style)
                }));
        let ui = Controls::new(*t).button_size(ButtonSize::Sm);
        let size = ButtonSize::Sm.metrics(t);
        let mut content = row()
            .w_full()
            .padding(m.padding)
            .gap(m.content_gap)
            .center_y()
            .children(self.lead(placed))
            .child(words);
        if let Some(name) = &toast.action {
            let (act, id) = (self.action.clone(), placed.id.to_owned());
            let face = ui.button_face(&Toasts::action_key(placed.id), name, ButtonKind::Outline);
            content = content.child(button::bind(face, Status::Enabled, move |s: &mut S, tx| {
                if let Some(act) = &act {
                    act(s, &id, tx);
                }
            }));
        }
        let close = row()
            .center()
            .size(size.height, size.height)
            .radius(size.radius)
            .mr(-SPACE.inline)
            .label(self.close)
            .child(icon(&icons::X, size.icon).color(t.muted).a11y_hidden());
        content.child(model.close_button(
            placed.id,
            feedback(close, *t, Status::Enabled, true),
            bind,
        ))
    }

    fn lead(&self, placed: &Placed<'_>) -> Option<El> {
        let m = self.theme.metrics.toast;
        let t = &self.theme;
        let glyph = match placed.toast.kind {
            Kind::Plain => return None,
            Kind::Success => icon(&icons::CHECK_CIRCLE, m.icon).color(t.success),
            Kind::Error => icon(&icons::X_CIRCLE, m.icon).color(t.error),
            Kind::Loading => arc(placed.id, m.icon, t.muted, t.motion_scale()),
        };
        Some(glyph.a11y_hidden())
    }
}

fn stack(m: theme::Toast) -> leno_rune::toast::Stack {
    leno_rune::toast::Stack {
        width: m.width,
        gap: m.gap,
        peek: m.peek,
        shrink: m.shrink,
        travel: m.travel,
    }
}
