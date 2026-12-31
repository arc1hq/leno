// SPDX-License-Identifier: MIT-0

//! What popovers and dialogs share. Keep a [`Popup`] in the view and build a
//! fresh [`Panel`] on each render.

use gpui::{AnyElement, App, ClickEvent, Div, Role, SharedString, Window, div, prelude::*, px};
pub use leno_gpui::panels::Popup;
use leno_gpui::panels::Surface;

use super::{
    button::ButtonKind,
    controls::Controls,
    popup::{RING, elevated, surface},
    style::{Theme, typography},
    theme::{Density, MOTION, SHADOW, SPACE, TYPE},
};

type Confirm = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The trigger, title, description and dismiss action for one popup.
#[must_use]
pub struct Panel {
    pub(crate) theme: Theme,
    trigger: SharedString,
    pub(crate) title: SharedString,
    pub(crate) description: SharedString,
    close: SharedString,
    disabled: bool,
    leading: Option<AnyElement>,
    pub(crate) content: Option<AnyElement>,
    media: Option<AnyElement>,
    confirm: Option<(SharedString, Confirm)>,
}

impl Panel {
    pub fn new(
        theme: Theme,
        trigger: impl Into<SharedString>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        close: impl Into<SharedString>,
    ) -> Self {
        Self {
            theme,
            trigger: trigger.into(),
            title: title.into(),
            description: description.into(),
            close: close.into(),
            disabled: false,
            leading: None,
            content: None,
            media: None,
            confirm: None,
        }
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Disable the trigger without preventing dismissal of an open panel.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Place a decorative glyph before the trigger label.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// Insert a custom element between the description and actions.
    pub fn content(mut self, element: impl IntoElement) -> Self {
        self.content = Some(element.into_any_element());
        self
    }

    /// Display an icon beside the title.
    pub fn media(mut self, element: impl IntoElement) -> Self {
        self.media = Some(element.into_any_element());
        self
    }

    /// Add an explicit confirmation. The handler runs after dismissal and
    /// only when this action is activated. Alert dialogs use danger styling.
    pub fn confirm(
        mut self,
        label: impl Into<SharedString>,
        confirm: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.confirm = Some((label.into(), Box::new(confirm)));
        self
    }

    pub(crate) fn actions(&mut self, popup: &Popup) -> Div {
        let m = self.theme.metrics.panel;
        let controls = Controls::new(self.theme);
        let min_width = if popup.is_modal() {
            self.theme.sizes().action_width
        } else {
            m.popover_action_width
        };
        let kind = if self.confirm.is_some() || !popup.is_modal() {
            ButtonKind::Outline
        } else {
            ButtonKind::Primary
        };
        let open = popup.is_open();
        let close = popup.clone();
        let dismiss = controls
            .button(
                format!("{}-close", popup.id()),
                self.close.clone(),
                kind,
                move |event, window, cx| {
                    close.dismiss(event, window, cx);
                },
            )
            .tab_stop(open)
            .when(open, |el| el.track_focus(popup.close_focus()))
            .min_w(px(min_width))
            .when(!popup.is_modal(), |el| el.h(px(m.popover_action_height)));
        let actions = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .justify_end()
            .gap(px(SPACE.stack))
            .child(dismiss);
        let Some((label, confirm)) = self.confirm.take() else {
            return actions;
        };
        let kind = if popup.is_alert() {
            ButtonKind::Danger
        } else {
            ButtonKind::Primary
        };
        let popover = !popup.is_modal();
        let popup = popup.clone();
        actions.child(
            controls
                .button(
                    format!("{}-confirm", popup.id()),
                    label,
                    kind,
                    move |event, window, cx| {
                        if popup.dismiss(event, window, cx) {
                            confirm(event, window, cx);
                        }
                    },
                )
                .tab_stop(open)
                .when(popover, |el| el.h(px(m.popover_action_height)))
                .min_w(px(min_width)),
        )
    }

    pub(crate) fn header(&mut self) -> Div {
        let m = self.theme.metrics.panel;
        let title = typography(
            div()
                .id("heading")
                .flex_1()
                .min_w_0()
                .role(Role::Heading)
                .aria_level(2)
                .child(self.title.clone()),
            TYPE.title,
        );
        let mut header = div().flex().items_center().gap(px(SPACE.stack));
        if let Some(media) = self.media.take() {
            header = header.child(
                div()
                    .size(px(m.media_size))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(self.theme.radii.lg))
                    .bg(self.theme.soft)
                    .border_1()
                    .border_color(self.theme.border)
                    .child(media),
            );
        }
        header.child(title)
    }

    /// The description, below the header.
    pub(crate) fn describe(&self) -> Div {
        let t = self.theme;
        let gap = if self.media.is_some() {
            SPACE.group
        } else {
            t.metrics.panel.description_gap
        };
        typography(
            div()
                .text_color(t.muted)
                .mt(px(gap))
                .child(self.description.clone()),
            TYPE.body,
        )
    }

    /// Bind the trigger and popup together. Modal focus starts on close
    /// unless `Popup::set_initial_focus` names a custom child.
    pub fn build(self, popup: &Popup, window: &mut Window, cx: &mut App) -> Div {
        self.bind(popup, Self::surface, window, cx)
    }

    pub(crate) fn bind(
        mut self,
        popup: &Popup,
        surface: impl FnOnce(Self, &Popup, &Window) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        if popup.is_modal() && !popup.has_initial_focus() {
            popup.set_initial_focus(Some(popup.close_focus().clone()));
        }
        let t = self.theme;
        let controls = Controls::new(t).disabled(self.disabled);
        let trigger = controls
            .button_row(
                format!("{}-trigger", popup.id()),
                self.trigger.clone(),
                ButtonKind::Trigger,
            )
            .when_some(self.leading.take(), ParentElement::child)
            .child(self.trigger.clone());
        popup.render(
            trigger,
            self.disabled,
            |window| surface(self, popup, window),
            window,
            cx,
        )
    }

    fn surface(mut self, popup: &Popup, window: &Window) -> Surface {
        let m = self.theme.metrics.panel;
        let t = self.theme;
        let viewport = popup.available_size(window);
        let body = div()
            .id(popup.id())
            .flex()
            .flex_col()
            .aria_label(self.title.clone())
            .aria_description(self.description.clone());
        let (body, motion) = if popup.is_modal() {
            (
                elevated(body, &t, SHADOW.modal_near, SHADOW.modal_far)
                    .rounded(px(t.radii.dialog))
                    .w((viewport.width * m.dialog_fraction).min(px(m.dialog_width)))
                    .max_h(viewport.height * m.dialog_fraction)
                    .p(px(SPACE.card))
                    .gap(px(SPACE.section)),
                MOTION.modal,
            )
        } else {
            (
                surface(body, &t)
                    .w(viewport.width.min(px(m.popover_width)))
                    .max_h(viewport.height)
                    .p(px(m.popover_inset))
                    .gap(px(SPACE.stack)),
                MOTION.overlay,
            )
        };
        // Before the header, which takes the media.
        let description = self.describe();
        let content = div()
            .id(format!("{}-body", popup.id()))
            .min_h_0()
            .overflow_y_scroll()
            .mx(px(-RING))
            .px(px(RING))
            .mb(px(-RING))
            .pb(px(RING))
            .child(self.header())
            .child(description)
            .when_some(self.content.take(), |el, content| {
                el.child(div().mt(px(SPACE.group)).child(content))
            });
        let panel = body.child(content).child(self.actions(popup));
        Surface::new(panel).backdrop(div().bg(t.scrim)).motion(
            motion.seconds * t.motion_scale(),
            MOTION.exit.seconds * t.motion_scale(),
        )
    }
}
