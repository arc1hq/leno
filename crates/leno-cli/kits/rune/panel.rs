// SPDX-License-Identifier: MIT-0

//! The parts that a popover and the dialogs share.

use super::button::{ButtonKind, trigger_row};
use super::controls::Controls;
use super::popup::{RING, anchored_on, description, elevated, modal_transition, surface};
use super::style::{Theme, label};
use super::theme::{Density, MOTION, SHADOW, SPACE, TYPE};
use rune::{Align, El, ScrollSpec, Side, Transition, col, el, row};

pub use leno_rune::popup::Popup;

pub(crate) fn modal(popup: Popup) -> Popup {
    let close = format!("{}-close", popup.id());
    popup.initial_focus(close)
}

/// A trigger and labelled, described surface with an optional custom body.
/// The controller determines the focus, dismissal and accessibility policies.
#[must_use]
pub struct Panel<'a> {
    theme: Theme,
    trigger: &'a str,
    title: &'a str,
    description: &'a str,
    close: &'a str,
    disabled: bool,
    leading: Option<El>,
    media: Option<El>,
    content: Option<El>,
}

impl<'a> Panel<'a> {
    /// Supply the trigger, heading, body text and close or cancel label.
    pub fn new(
        theme: Theme,
        trigger: &'a str,
        title: &'a str,
        description: &'a str,
        close: &'a str,
    ) -> Self {
        Self {
            theme,
            trigger,
            title,
            description,
            close,
            disabled: false,
            leading: None,
            media: None,
            content: None,
        }
    }

    /// Use compact trigger and action buttons.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    /// Disable the trigger. An already open panel can still be dismissed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Place a glyph before the trigger label.
    pub fn leading(mut self, glyph: El) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Place a framed glyph beside the title.
    pub fn media(mut self, glyph: El) -> Self {
        self.media = Some(glyph);
        self
    }

    /// Insert application content between the description and actions.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    pub(crate) fn action(&self, key: &str, name: &str, kind: ButtonKind) -> El {
        Controls::new(self.theme)
            .button_face(key, name, kind)
            .center()
            .min_w(self.theme.sizes().action_width)
    }

    fn header(&mut self, popup: &Popup, anchored_panel: bool) -> El {
        let m = self.theme.metrics.panel;
        let t = &self.theme;
        let title = popup.title(
            label(self.title, TYPE.title, t.ink)
                .level(2)
                .min_w(0.)
                .wrap(),
        );
        let mut header = col().w_full();
        header = if let Some(glyph) = self.media.take() {
            let frame = row()
                .size(m.media_size, m.media_size)
                .center()
                .radius(t.radii.lg)
                .fill(t.soft)
                .border(1.0, t.border)
                .child(glyph);
            header.gap(SPACE.group).child(
                row()
                    .w_full()
                    .gap(SPACE.stack)
                    .center_y()
                    .child(frame)
                    .child(title.shrink().grow(1.0)),
            )
        } else {
            header.gap(m.description_gap).child(title.w_full())
        };
        let available = if anchored_panel {
            m.popover_width - 2.0 * m.popover_inset
        } else {
            m.dialog_width - 2.0 * SPACE.card
        };
        header.child(popup.description(description(self.description, t, available)))
    }

    pub(crate) fn render<S: 'static>(
        mut self,
        popup: &Popup,
        bind: impl Fn(&mut S) -> &mut Popup + Clone + 'static,
        anchored_panel: bool,
        confirm: Option<El>,
    ) -> El {
        let m = self.theme.metrics.panel;
        let t = self.theme;
        let mut button = trigger_row(&t, self.disabled);
        if let Some(glyph) = self.leading.take() {
            button = button.child(glyph);
        }
        let font = self.theme.control().font;
        let button = button
            .label(self.trigger)
            .child(label(self.trigger, font, t.ink).a11y_hidden());
        let root = col().child(popup.trigger(button, bind.clone()));
        if !popup.is_open() {
            return root;
        }
        let kind = if anchored_panel || confirm.is_some() {
            ButtonKind::Outline
        } else {
            ButtonKind::Primary
        };
        let mut close = self.action(&format!("{}-close", popup.id()), self.close, kind);
        if anchored_panel {
            close = close
                .h(m.popover_action_height)
                .min_w(m.popover_action_width);
        }
        let mut actions = row()
            .w_full()
            .flex_wrap()
            .justify_end()
            .gap(SPACE.stack)
            .child(popup.close_button(close, bind.clone()));
        if let Some(action) = confirm {
            actions = actions.child(action);
        }
        let header = self.header(popup, anchored_panel);
        let (root, body, (inset, gap)) = if anchored_panel {
            (
                root,
                anchored_on(
                    surface(t),
                    popup.id(),
                    Side::Bottom,
                    Align::Center,
                    t.motion_scale(),
                )
                .w(m.popover_width),
                (m.popover_inset, SPACE.stack),
            )
        } else {
            let backdrop = popup.backdrop_with_transition(
                el().fill(t.scrim),
                modal_transition(Transition::opacity(), &t),
            );
            (
                root.child(backdrop),
                elevated(&t, SHADOW.modal_near, SHADOW.modal_far)
                    .radius(t.radii.dialog)
                    .w_frac(m.dialog_fraction)
                    .max_h_frac(m.dialog_fraction)
                    .max_w(m.dialog_width),
                (SPACE.card, SPACE.section),
            )
        };
        let mut details = col()
            .key(format!("{}-body", popup.id()))
            .w_full()
            .min_h(0.)
            .shrink()
            .scroll(ScrollSpec::default())
            .px(RING)
            .pb(RING)
            .gap(SPACE.group)
            .child(header);
        if let Some(content) = self.content {
            details = details.child(content);
        }
        let body = body
            .px(inset - RING)
            .py(inset)
            .gap(gap - RING)
            .child(details)
            .child(actions.px(RING));
        let transition =
            (!anchored_panel).then(|| modal_transition(Transition::scale(MOTION.enter_scale), &t));
        root.child(popup.surface_with_transition(
            popup.described(popup.labelled(body)),
            bind,
            transition,
        ))
    }
}
