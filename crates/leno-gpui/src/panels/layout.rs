use gpui::{
    Anchor, Anchored, App, Axis, Bounds, Deferred, Div, MouseButton, Pixels, Role, Size, Stateful,
    Window, anchored, deferred, div, point, prelude::*, px,
};
use leno::{
    Side,
    behavior::popup_controller::{Interaction, Outside, OutsidePress, Source},
    pattern::dialog::{Part, Press, Rules},
};

use super::{
    Popup,
    slide::Slider,
    snaps::{Sheet, Snaps},
    source,
};
use crate::{
    choices::{Status, button},
    cover::is_covered,
    held::released,
};

/// The space [`attached`] keeps between a panel and the window edge.
pub(crate) const MARGIN: Pixels = px(8.);

fn attachment(edge: Anchor, gap: Pixels) -> (Axis, gpui::Point<Pixels>) {
    match edge {
        Anchor::LeftCenter => (Axis::Horizontal, point(-gap, px(0.))),
        Anchor::RightCenter => (Axis::Horizontal, point(gap, px(0.))),
        Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => {
            (Axis::Vertical, point(px(0.), -gap))
        }
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => {
            (Axis::Vertical, point(px(0.), gap))
        }
    }
}

/// Attach a panel to a trigger edge. GPUI flips to the opposite side when
/// that leaves more room and shifts the panel into the window on overflow.
pub fn attached(target: Bounds<Pixels>, edge: Anchor, gap: Pixels) -> Anchored {
    let (axis, offset) = attachment(edge, gap);
    anchored()
        .attach(target, edge)
        .anchor(edge.other_side_along(axis))
        .offset(offset)
        .snap_to_window_with_margin(MARGIN)
}

/// The space an [`attached`] panel has on the side of the trigger with more.
pub(crate) fn room(
    target: Bounds<Pixels>,
    edge: Anchor,
    gap: Pixels,
    viewport: Size<Pixels>,
) -> Size<Pixels> {
    let mut room = gpui::size(
        (viewport.width - MARGIN * 2.).max(px(1.)),
        (viewport.height - MARGIN * 2.).max(px(1.)),
    );
    let limit = |span: Pixels, before: Pixels, after: Pixels| {
        (before.max(after) - gap - MARGIN).clamp(px(1.), span)
    };
    match attachment(edge, gap).0 {
        Axis::Horizontal => {
            room.width = limit(room.width, target.left(), viewport.width - target.right());
        }
        Axis::Vertical => {
            room.height = limit(room.height, target.top(), viewport.height - target.bottom());
        }
    }
    room
}

/// Caller-supplied panel and optional backdrop. Set the accessible name on
/// `body` with `aria_label`. A backdrop is mounted only for modal panels.
#[must_use]
pub struct Surface {
    body: Stateful<Div>,
    backdrop: Div,
    enter: f32,
    exit: f32,
    top: Option<f32>,
    edge: Option<Side>,
    snaps: Option<Snaps>,
}

impl Surface {
    pub fn new(body: Stateful<Div>) -> Self {
        Self {
            body,
            backdrop: div(),
            enter: 0.,
            exit: 0.,
            top: None,
            edge: None,
            snaps: None,
        }
    }

    /// Place a modal panel this share of the window's height below its top,
    /// instead of in the middle.
    pub fn top(mut self, share: f32) -> Self {
        self.top = Some(share.clamp(0., 1.));
        self
    }

    /// Attach a modal panel to an edge of the window. It slides in from there
    /// instead of fading, and the backdrop fades with it. See
    /// [`Popup::drag_area`].
    pub fn edge(mut self, side: Side) -> Self {
        self.edge = Some(side);
        self
    }

    /// Let a panel on an edge rest at several sizes. It is laid out at the size
    /// it shows, so its body must fill the height of a panel at the top or
    /// bottom and the width of one at the sides. Parts that do not fit at the
    /// smallest size should scroll or be cut off. Add a
    /// [`Popup::snap_handle`] for the keyboard.
    pub fn snaps(mut self, snaps: Snaps) -> Self {
        self.snaps = Some(snaps);
        self
    }

    pub fn backdrop(mut self, element: Div) -> Self {
        self.backdrop = element;
        self
    }

    /// Fade durations in seconds. Reduced motion disables both transitions.
    pub fn motion(mut self, enter: f32, exit: f32) -> Self {
        self.enter = enter;
        self.exit = exit;
        self
    }
}

#[derive(Clone, Copy)]
enum Place {
    Middle,
    /// This share of the window's height below its top.
    Top(f32),
    Edge(Side),
}

impl Popup {
    /// Available space around the trigger after flipping and reserving the gap.
    /// Constrain a scrollable surface to this size to keep the trigger visible.
    pub fn available_size(&self, window: &Window) -> Size<Pixels> {
        let viewport = window.viewport_size();
        if self.is_modal() {
            return viewport;
        }
        let (edge, gap) = self.0.placement.get();
        room(self.0.bounds.get(), edge, gap, viewport)
    }

    /// Bind an unbound button face to a surface. The trigger remains mounted
    /// when the surface opens. Disabling the trigger keeps dismissal available.
    /// The surface builder runs only while opening, open or fading out.
    pub fn render(
        &self,
        trigger: Stateful<Div>,
        disabled: bool,
        surface: impl FnOnce(&Window) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let trigger = self.trigger(trigger, disabled);
        self.attach(trigger, |window, _| surface(window), window, cx)
    }

    /// Bind only the trigger, for one that sits inside a larger element. Pass that
    /// element to [`attach`](Self::attach).
    pub fn trigger(&self, trigger: Stateful<Div>, disabled: bool) -> Stateful<Div> {
        let popup = self.clone();
        let status = if disabled {
            Status::Disabled
        } else {
            Status::Enabled
        };
        button(
            trigger.aria_expanded(self.is_open()),
            status,
            move |event, window, cx| {
                popup.interact(Interaction::Press((), source(event)), window, cx);
            },
        )
        .when(!disabled, |el| el.track_focus(self.trigger_focus()))
    }

    /// Place the surface beside `anchor`, such as a field with its trigger in it.
    /// Presses on the anchor do not dismiss the surface.
    pub fn attach(
        &self,
        anchor: impl IntoElement,
        surface: impl FnOnce(&mut Window, &mut App) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let popup = self.clone();
        let root = div()
            .flex()
            .flex_col()
            .child(anchor)
            .on_children_prepainted(move |bounds, window, _| {
                if let Some(&bounds) = bounds.first()
                    && popup.0.bounds.replace(bounds) != bounds
                    && popup.is_open()
                    && !popup.is_modal()
                {
                    window.refresh();
                }
            });
        root.children(self.surface(surface, window, cx))
    }

    /// A modal surface that no trigger opens. Call [`Self::open`] to show it.
    pub fn layer(
        &self,
        surface: impl FnOnce(&Window) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        div().children(self.surface(|window, _| surface(window), window, cx))
    }

    fn surface(
        &self,
        surface: impl FnOnce(&mut Window, &mut App) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Deferred> {
        let open = self.is_open();
        if !open && !self.0.fade.visible() && !self.0.slide.visible() && !self.0.rest.visible() {
            return None;
        }
        let mut surface = surface(window, cx);
        let duration = if open { surface.enter } else { surface.exit };
        let edge = surface.edge.filter(|_| self.is_modal());
        let snaps = surface.snaps.take().filter(|_| edge.is_some());
        let sized = snaps.is_some();
        self.0.rest.set(edge.unwrap_or_default(), snaps);
        // A panel on an edge moves by this share instead.
        let opacity = match edge {
            Some(_) if sized => {
                self.0.slide.reset();
                // Its size is known once it is measured.
                f32::from(open || self.0.rest.visible())
            }
            Some(side) => self.0.slide.step(open, side, duration, window, cx),
            None => self.0.fade.step(open, duration, window, cx),
        };
        if !open {
            if opacity <= 0. {
                self.0.focus_guard.take();
                return None;
            }
            self.skip_exiting_panel(window, cx);
        }
        let popup = self.clone();
        let role = if self.is_alert() {
            Role::AlertDialog
        } else {
            Role::Dialog
        };
        let panel = surface
            .body
            .occlude()
            .role(role)
            .track_focus(&self.0.scope)
            .tab_group()
            .when(open, |panel| {
                released(panel).on_key_down(move |event, window, cx| popup.key(event, window, cx))
            })
            .when(!open, |panel| {
                panel.child(div().absolute().inset_0().occlude())
            });
        let priority = self.0.priority.get();
        let layer = if self.is_modal() {
            let place = match (surface.edge, surface.top) {
                (Some(side), _) => Place::Edge(side),
                (None, Some(share)) => Place::Top(share),
                (None, None) => Place::Middle,
            };
            let motion = sized.then_some((open, duration));
            self.modal(panel, surface.backdrop, place, opacity, motion, window)
        } else {
            let target = self.0.bounds.get();
            if target.is_empty() {
                return None;
            }
            let popup = self.clone();
            let (edge, gap) = self.0.placement.get();
            let panel = panel.opacity(opacity).when(open, |panel| {
                panel.on_mouse_down_out(move |event, window, cx| {
                    if event.button != MouseButton::Left
                        || target.contains(&event.position)
                        || !popup.is_top(window, cx)
                        || is_covered(event.position, window, cx)
                    {
                        return;
                    }
                    if priority > 1 {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                    popup.outside(Outside::Down, window, cx);
                })
            });
            attached(target, edge, gap).child(panel)
        };
        Some(deferred(layer).priority(priority))
    }

    fn modal(
        &self,
        panel: Stateful<Div>,
        backdrop: Div,
        place: Place,
        opacity: f32,
        snaps: Option<(bool, f32)>,
        window: &Window,
    ) -> Anchored {
        let size = window.viewport_size();
        let layer = div().flex().w(size.width).h(size.height);
        if let Some((open, seconds)) = snaps {
            let sheet = Sheet {
                popup: self.clone(),
                panel: panel.into_any_element(),
                backdrop: Some(backdrop),
                drawn: None,
                open,
                seconds,
            };
            return anchored()
                .position(point(px(0.), px(0.)))
                .child(layer.overflow_hidden().child(sheet));
        }
        let backdrop = self.backdrop(backdrop);
        let layer = match place {
            Place::Middle => layer.items_center().justify_center(),
            Place::Top(share) => layer.items_start().justify_center().pt(size.height * share),
            Place::Edge(Side::Top) => layer.flex_col().justify_start(),
            Place::Edge(Side::Bottom) => layer.flex_col().justify_end(),
            Place::Edge(Side::Left) => layer.justify_start(),
            Place::Edge(Side::Right) => layer.justify_end(),
        };
        let layer = match place {
            Place::Middle | Place::Top(_) => layer.opacity(opacity).child(backdrop).child(panel),
            Place::Edge(edge) => {
                let slider = Slider {
                    popup: self.clone(),
                    panel: panel.into_any_element(),
                    side: edge,
                    shown: opacity,
                };
                layer
                    .overflow_hidden()
                    .child(backdrop.opacity(opacity.clamp(0., 1.)))
                    .child(slider)
            }
        };
        anchored().position(point(px(0.), px(0.))).child(layer)
    }

    /// Keep the pointer off the page, and close on a press.
    pub(super) fn backdrop(&self, backdrop: Div) -> Stateful<Div> {
        let popup = self.clone();
        backdrop
            .id(format!("{}-backdrop", self.id()))
            .absolute()
            .inset_0()
            .occlude()
            .on_click(move |_, window, cx| {
                let rules = if popup.is_alert() {
                    Rules::alert()
                } else {
                    Rules::dialog()
                };
                let press = Press {
                    primary: true,
                    began: Part::Backdrop,
                    ended: Part::Backdrop,
                };
                if rules
                    .backdrop_press(press, popup.is_top(window, cx))
                    .is_some()
                {
                    popup.outside(Outside::Release, window, cx);
                }
            })
    }

    fn outside(&self, phase: Outside, window: &mut Window, cx: &mut App) {
        self.interact(
            Interaction::Outside(OutsidePress {
                phase,
                source: Source::Mouse,
                focusable: false,
            }),
            window,
            cx,
        );
    }
}
