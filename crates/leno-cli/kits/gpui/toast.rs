// SPDX-License-Identifier: MIT-0

//! Brief messages stacked in the window's bottom right corner. Store one
//! [`Toasts`] per window, add messages from any handler and mount one
//! [`Toaster`] at the root of its view.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, MouseButton, SharedString, Stateful, StyleRefinement, Window, div,
    prelude::*, px,
};
pub use leno_gpui::toast::{Direction, Kind, Priority, Toast, Toasts};
use leno_gpui::{
    choices::{self, Status},
    toast::{Face, Item, Motion, Region, SWIPE, Stack},
};

use super::{
    button::ButtonKind,
    controls::{ButtonSize, Controls},
    icons,
    popup::{elevated, elevation},
    spinner::spinner,
    style::{Theme, restyle, ring, typography},
    theme::{self, FOCUS, SHADOW, SPACE},
};

type Action = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Draws a [`Toasts`] stack above the rest of the window.
#[must_use]
pub struct Toaster {
    theme: Theme,
    lift: f32,
    swipe: Vec<Direction>,
    label: SharedString,
    close: SharedString,
    action: Option<Action>,
    card_style: StyleRefinement,
    title_style: StyleRefinement,
    description_style: StyleRefinement,
}

impl Toaster {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            lift: 0.,
            swipe: SWIPE.to_vec(),
            label: "Notifications".into(),
            close: "Close".into(),
            action: None,
            card_style: StyleRefinement::default(),
            title_style: StyleRefinement::default(),
            description_style: StyleRefinement::default(),
        }
    }

    /// Raise the stack, such as above a status bar.
    pub fn lift(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }

    /// The directions a swipe dismisses in. The default is down and right.
    pub fn swipe(mut self, directions: &[Direction]) -> Self {
        self.swipe = directions.to_vec();
        self
    }

    /// Name the region. The default is "Notifications".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Name each close button. The default is "Close".
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close = label.into();
        self
    }

    /// Run a toast's action, given its ID. The toast stays open until you close it.
    pub fn on_action(mut self, act: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.action = Some(Rc::new(act));
        self
    }

    /// Restyle every card.
    pub fn style_card(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.card_style = style(self.card_style);
        self
    }

    /// Restyle every title.
    pub fn style_title(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.title_style = style(self.title_style);
        self
    }

    /// Restyle every description.
    pub fn style_description(
        mut self,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.description_style = style(self.description_style);
        self
    }

    /// Mount this once, as a child of the window's root element.
    pub fn build(self, model: &Toasts, window: &mut Window, cx: &mut App) -> AnyElement {
        let m = self.theme.metrics.toast;
        let scale = self.theme.motion_scale();
        let motion = Motion {
            stack: m.stack.seconds * scale,
            back: m.back.seconds * scale,
            fade: m.fade * scale,
            pulse: m.pulse.seconds * scale,
            pulse_scale: m.pulse_scale,
            pulse_hold: m.pulse_hold * scale,
        };
        let region = Region::new(stack(m))
            .inset(m.inset)
            .lift(self.lift)
            .estimate(m.estimate)
            .motion(motion)
            .swipe(&self.swipe)
            .label(self.label.clone());
        model.render(region, |item, _, _| self.face(model, item), window, cx)
    }

    fn face(&self, model: &Toasts, item: &Item) -> Face {
        let m = self.theme.metrics.toast;
        let t = &self.theme;
        let id = SharedString::from(item.id.to_owned());
        let (near, far) = (SHADOW.modal_near, SHADOW.modal_far);
        let focused = elevation(t, near, far)
            .into_iter()
            .chain([ring(t.focus, FOCUS.width)])
            .collect();
        let card = elevated(div().id(id.clone()), t, near, far)
            .debug_selector(|| format!("toast-{id}"))
            .focus_visible(|s| s.shadow(focused));
        let card = restyle(card, &self.card_style);
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(SPACE.tight))
            .child(
                restyle(
                    typography(div(), m.title).text_color(t.ink),
                    &self.title_style,
                )
                .child(item.toast.title.clone()),
            )
            .children(item.toast.description.clone().map(|text| {
                let line = typography(div(), m.description).text_color(t.muted);
                restyle(line, &self.description_style).child(text)
            }));
        let content = div()
            .flex()
            .items_center()
            .w_full()
            .p(px(m.padding))
            .gap(px(m.content_gap))
            .children(self.lead(item.toast.kind))
            .child(words)
            .children(self.action(item))
            .child(self.close(model, item));
        Face::new(card, content)
    }

    fn lead(&self, kind: Kind) -> Option<AnyElement> {
        let m = self.theme.metrics.toast;
        let t = &self.theme;
        let side = m.icon;
        Some(match kind {
            Kind::Plain => return None,
            Kind::Success => icons::CHECK_CIRCLE.draw(side, t.success).into_any_element(),
            Kind::Error => icons::X_CIRCLE.draw(side, t.error).into_any_element(),
            Kind::Loading => div()
                .relative()
                .flex_none()
                .size(px(side))
                .child(spinner(side, t.muted, t.motion_scale()))
                .into_any_element(),
        })
    }

    fn action(&self, item: &Item) -> Option<Div> {
        let label = item.toast.action.clone()?;
        let face = self
            .controls()
            .button_face("action", label, ButtonKind::Outline);
        let (act, id) = (self.action.clone(), item.id.to_owned());
        Some(pressable(item, "action", face, move |window, cx| {
            if let Some(act) = &act {
                act(&id, window, cx);
            }
        }))
    }

    fn close(&self, model: &Toasts, item: &Item) -> Div {
        let size = ButtonSize::Sm.metrics(&self.theme);
        let face = self
            .controls()
            .button_row("close", self.close.clone(), ButtonKind::Ghost)
            .size(px(size.height))
            .p_0()
            .child(icons::X.draw(size.icon, self.theme.muted));
        let (model, id) = (model.clone(), item.id.to_owned());
        pressable(item, "close", face, move |_, cx| model.dismiss(&id, cx)).mr(px(-SPACE.inline))
    }

    fn controls(&self) -> Controls {
        Controls::new(self.theme).button_size(ButtonSize::Sm)
    }
}

/// A button that does not start a swipe. A leaving toast keeps only its looks.
fn pressable(
    item: &Item,
    part: &str,
    face: Stateful<Div>,
    press: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let key = format!("toast-{}-{part}", item.id);
    let el = div().flex_none().debug_selector(move || key);
    if item.inert {
        return el.child(face);
    }
    let button = choices::button(face, Status::Enabled, move |_, window, cx| {
        press(window, cx);
    });
    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
}

fn stack(m: theme::Toast) -> Stack {
    Stack {
        width: m.width,
        gap: m.gap,
        peek: m.peek,
        shrink: m.shrink,
        travel: m.travel,
    }
}
