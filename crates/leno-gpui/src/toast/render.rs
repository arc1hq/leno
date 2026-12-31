use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AnyElement, App, Div, FocusHandle, Hitbox, HitboxBehavior, MouseButton, Role, SharedString,
    Stateful, Subscription, Window, accesskit::Live, anchored, canvas, deferred, div, point,
    prelude::*, px,
};
use leno::pattern::toast::{Pose, Shown};
use web_time::Instant;

use super::{Direction, Priority, SWIPE, Stack, Toast, Toasts};
use crate::{fade::Fade, scope::Scope, spring::Spring};

/// Above every popup and its backdrop, below the tooltips at 10,000.
const LAYER: usize = 9_000;

/// Settling distances for pixels and for scales.
const NEAR: f32 = 0.1;
const CLOSE: f32 = 0.001;

/// Durations in seconds. The default skips every transition, and so does
/// reduced motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// The spring that arranges the stack.
    pub stack: f32,
    /// The spring that returns a released swipe.
    pub back: f32,
    /// The fade of a leaving toast and of content behind the front.
    pub fade: f32,
    /// The spring that swells a toast added again, how far, and for how long.
    pub pulse: f32,
    pub pulse_scale: f32,
    pub pulse_hold: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            stack: 0.,
            back: 0.,
            fade: 0.,
            pulse: 0.,
            pulse_scale: 1.,
            pulse_hold: 0.,
        }
    }
}

/// Where the stack sits in its window and how it moves.
#[derive(Clone, Debug)]
#[must_use]
pub struct Region {
    stack: Stack,
    inset: f32,
    lift: f32,
    estimate: f32,
    motion: Motion,
    swipe: Vec<Direction>,
    label: SharedString,
}

impl Region {
    pub fn new(stack: Stack) -> Self {
        Self {
            stack,
            inset: 0.,
            lift: 0.,
            estimate: 0.,
            motion: Motion::default(),
            swipe: SWIPE.to_vec(),
            label: "Notifications".into(),
        }
    }

    /// Space to the window's right and bottom edges. A narrow window keeps it
    /// on the left too.
    pub fn inset(mut self, inset: f32) -> Self {
        self.inset = inset;
        self
    }

    /// Raise the stack above something at the bottom of the window.
    pub fn lift(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }

    /// The height to assume for a toast before its first layout.
    pub fn estimate(mut self, height: f32) -> Self {
        self.estimate = height;
        self
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    /// Directions that dismiss a toast. An empty slice disables swiping.
    pub fn swipe(mut self, directions: &[Direction]) -> Self {
        self.swipe = directions.to_vec();
        self
    }

    /// The accessible name of the stack.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
}

/// The toast to draw.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
    pub id: &'a str,
    pub toast: &'a Toast,
    /// It is leaving or over the limit. Draw it without actions or roles.
    pub inert: bool,
}

/// A card and what it holds. The stack sizes and names the card, and lays out
/// the content at the stack's width to measure its height.
#[must_use]
pub struct Face {
    card: Stateful<Div>,
    content: AnyElement,
}

impl Face {
    pub fn new(card: Stateful<Div>, content: impl IntoElement) -> Self {
        Self {
            card,
            content: content.into_any_element(),
        }
    }
}

struct Springs {
    x: Spring,
    y: Spring,
    scale: Spring,
    height: Spring,
}

/// What one toast remembers between frames.
pub(super) struct Card {
    pub focus: FocusHandle,
    listeners: RefCell<Vec<Subscription>>,
    height: Rc<Cell<Option<f32>>>,
    springs: RefCell<Option<Springs>>,
    fade: Fade,
    content: Fade,
    drag: Cell<[Spring; 2]>,
    pulled: Cell<Option<leno::Point>>,
    pulsed: Cell<Option<Instant>>,
    pulse: Cell<Spring>,
    said: RefCell<Option<(u64, SharedString, Priority)>>,
}

/// A card's rectangle within the region, from its left and bottom edges.
struct Place {
    left: f32,
    bottom: f32,
    width: f32,
    height: f32,
    opacity: f32,
    content: f32,
}

impl Card {
    pub fn new(cx: &App) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            listeners: RefCell::default(),
            height: Rc::default(),
            springs: RefCell::default(),
            fade: Fade::default(),
            content: Fade::default(),
            drag: Cell::new([Spring::new(0.); 2]),
            pulled: Cell::default(),
            pulsed: Cell::default(),
            pulse: Cell::new(Spring::new(1.)),
            said: RefCell::default(),
        }
    }

    pub fn pulse(&self, now: Instant) {
        self.pulsed.set(Some(now));
    }

    pub fn say(&self, serial: u64, words: SharedString, priority: Priority) {
        self.said.replace(Some((serial, words, priority)));
    }

    /// Follow the pointer.
    pub fn pull(&self, offset: leno::Point) {
        self.pulled.set(Some(offset));
        self.drag.set(offset.map(Spring::new));
    }

    pub fn let_go(&self) {
        self.pulled.set(None);
    }

    fn drag(&self, seconds: f32, now: Instant) -> (leno::Point, bool) {
        let mut drag = self.drag.get();
        let mut moving = false;
        if self.pulled.get().is_none() {
            for spring in &mut drag {
                moving |= spring.step(0., seconds, NEAR, now);
            }
            self.drag.set(drag);
        }
        (drag.map(|spring| spring.value()), moving)
    }

    fn swell(&self, motion: &Motion, now: Instant) -> (f32, bool) {
        let Some(start) = self.pulsed.get() else {
            return (1., false);
        };
        let held = now.saturating_duration_since(start).as_secs_f32() < motion.pulse_hold;
        let target = if held { motion.pulse_scale } else { 1. };
        let mut pulse = self.pulse.get();
        let moving = pulse.step(target, motion.pulse, CLOSE, now) || held;
        self.pulse.set(pulse);
        if !moving {
            self.pulsed.set(None);
        }
        (pulse.value(), moving)
    }

    /// Advance every transition to this frame.
    fn place(
        &self,
        pose: &Pose,
        closing: bool,
        stack: &Stack,
        motion: &Motion,
        window: &Window,
        cx: &App,
    ) -> Place {
        let now = cx.background_executor().now();
        let mut springs = self.springs.borrow_mut();
        let arriving = springs.is_none();
        let springs = springs.get_or_insert_with(|| Springs {
            x: Spring::new(pose.x),
            y: Spring::new(pose.y + pose.height * stack.travel),
            scale: Spring::new(pose.scale),
            height: Spring::new(pose.height),
        });
        if arriving {
            self.fade.jump(true);
            self.content.jump(!pose.behind);
        }
        let mut moving = springs.x.step(pose.x, motion.stack, NEAR, now);
        moving |= springs.y.step(pose.y, motion.stack, NEAR, now);
        moving |= springs.scale.step(pose.scale, motion.stack, CLOSE, now);
        moving |= springs.height.step(pose.height, motion.stack, NEAR, now);
        let ([dx, dy], dragging) = self.drag(motion.back, now);
        let (swell, pulsing) = self.swell(motion, now);
        if moving || dragging || pulsing {
            window.request_animation_frame();
        }
        let scale = springs.scale.value() * swell;
        let (width, height) = (stack.width * scale, springs.height.value() * scale);
        let fade = if closing { motion.fade } else { motion.stack };
        Place {
            left: springs.x.value() + dx + (stack.width - width) / 2.,
            // Growing about the middle moves the bottom edge down.
            bottom: -springs.y.value() - dy - height * (1. - 1. / swell.max(CLOSE)) / 2.,
            width,
            height,
            opacity: self.fade.follow(pose.opacity > 0., fade, window, cx),
            content: self.content.follow(!pose.behind, motion.fade, window, cx),
        }
    }

    /// A node that a screen reader speaks when it appears.
    fn voice(&self) -> Option<impl IntoElement + use<>> {
        let (serial, words, priority) = self.said.borrow().clone()?;
        let (role, live) = match priority {
            Priority::Low => (Role::Status, Live::Polite),
            Priority::High => (Role::Alert, Live::Assertive),
        };
        let node = div()
            .id(("announcement", serial))
            .absolute()
            .role(role)
            .aria_label(words.clone())
            .aria_value(words)
            .a11y_synthetic_children(move |tree| tree.parent_node().set_live(live));
        Some(node)
    }
}

impl Toasts {
    /// Draw the stack above everything else in the window. Mount it once, at
    /// the root of the view. The builder draws each toast on every render.
    pub fn render(
        &self,
        region: Region,
        face: impl Fn(&Item, &mut Window, &mut App) -> Face,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.sync(window, cx);
        if self.is_empty() {
            return div().into_any_element();
        }
        self.catch_jump(window, cx);
        let viewport = window.viewport_size();
        let room = viewport.width.as_f32() - region.inset * 2.;
        let stack = Stack {
            width: region.stack.width.min(room).max(0.),
            ..region.stack
        };
        let motion = if cx.reduce_motion() {
            Motion::default()
        } else {
            region.motion
        };
        let (entries, extent) = {
            let store = self.0.store.borrow();
            let shown = store.shown();
            let layout = stack.layout(&shown, store.expanded(), |id| {
                let mut height = None;
                self.card(id, |card| height = card.height.get());
                height.unwrap_or(region.estimate)
            });
            let entry = |(s, pose): (&Shown<Toast>, Pose)| {
                (s.id.to_owned(), s.data.clone(), s.closing, s.limited, pose)
            };
            let entries: Vec<_> = shown.iter().zip(layout.poses).map(entry).collect();
            (entries, layout.extent)
        };
        let mut frames = Vec::new();
        // Paint the front toast last and keep it first for the keyboard.
        for (index, (id, toast, closing, limited, pose)) in entries.into_iter().enumerate().rev() {
            let card = self.mounted(&id, window, cx);
            let place = card.place(&pose, closing, &stack, &motion, window, cx);
            let item = Item {
                id: &id,
                toast: &toast,
                inert: closing || limited,
            };
            let face = face(&item, window, cx);
            let order = isize::try_from(index).unwrap_or(isize::MAX);
            frames.push(self.frame(&card, &item, face, &place, &stack, &region, order));
            frames.extend(card.voice().map(IntoElement::into_any_element));
        }
        let body = div()
            .id("toasts")
            .role(Role::Region)
            .aria_label(region.label)
            .tab_group()
            .absolute()
            .right(px(region.inset))
            .bottom(px(region.inset + region.lift))
            .w(px(stack.width))
            .h(px(extent))
            .children(frames)
            .child(self.sensor());
        let layer = div()
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .child(body);
        let scoped = Scope::new(&self.0.scope, layer);
        deferred(anchored().position(point(px(0.), px(0.))).child(scoped))
            .priority(LAYER)
            .into_any_element()
    }

    /// The toast's state, watching its focus from the first render on.
    fn mounted(&self, id: &str, window: &mut Window, cx: &mut App) -> Rc<Card> {
        let card = self
            .0
            .cards
            .borrow_mut()
            .entry(id.to_owned())
            .or_insert_with(|| Rc::new(Card::new(cx)))
            .clone();
        if card.listeners.borrow().is_empty() {
            let watch = || {
                let state = Rc::downgrade(&self.0);
                let id = id.to_owned();
                move |window: &mut Window, cx: &mut App| {
                    // Focus listeners run inside a draw, where a refresh is lost.
                    let (state, id) = (state.clone(), id.clone());
                    window.defer(cx, move |window, cx| {
                        if let Some(toasts) = state.upgrade().map(Self) {
                            toasts.focus_moved(&id, window, cx);
                        }
                    });
                }
            };
            let leave = watch();
            let listeners = vec![
                window.on_focus_in(&card.focus, cx, watch()),
                window.on_focus_out(&card.focus, cx, move |_, window, cx| leave(window, cx)),
            ];
            card.listeners.replace(listeners);
        }
        card
    }

    #[expect(clippy::too_many_arguments, reason = "one call per toast")]
    fn frame(
        &self,
        card: &Rc<Card>,
        item: &Item,
        face: Face,
        place: &Place,
        stack: &Stack,
        region: &Region,
        order: isize,
    ) -> AnyElement {
        let own = card.height.get().unwrap_or(region.estimate);
        let height = card.height.clone();
        let content = div()
            .absolute()
            .left(px((place.width - stack.width) / 2.))
            .top(px((place.height - own) / 2.))
            .w(px(stack.width))
            .opacity(place.content)
            .child(face.content)
            .on_children_prepainted(move |bounds, window, cx| {
                let measured = bounds.first().map(|bounds| bounds.size.height.as_f32());
                if height.replace(measured) != measured {
                    window.defer(cx, |window, _| window.refresh());
                }
            });
        let surface = face
            .card
            .absolute()
            .size_full()
            .overflow_hidden()
            .opacity(place.opacity)
            .child(content);
        let surface = if item.inert {
            surface
        } else {
            self.bind(surface, card, item, &region.swipe)
        };
        div()
            .tab_index(order)
            .tab_stop(false)
            .tab_group()
            .absolute()
            .left(px(place.left))
            .bottom(px(place.bottom))
            .w(px(place.width))
            .h(px(place.height))
            .child(surface)
            .into_any_element()
    }

    fn bind(
        &self,
        surface: Stateful<Div>,
        card: &Card,
        item: &Item,
        directions: &[Direction],
    ) -> Stateful<Div> {
        let id: SharedString = item.id.to_owned().into();
        let directions: Rc<[Direction]> = directions.into();
        surface
            .role(Role::Group)
            .aria_label(item.toast.title.clone())
            .when_some(item.toast.description.clone(), Stateful::aria_description)
            .track_focus(&card.focus)
            .occlude()
            .on_key_down({
                let (toasts, id) = (self.clone(), id.clone());
                move |event, window, cx| toasts.key(&id, event, window, cx)
            })
            .on_mouse_down(MouseButton::Left, {
                let (toasts, id, directions) = (self.clone(), id.clone(), directions.clone());
                move |event, _, cx| toasts.grabbed(&id, &directions, event, cx)
            })
            .on_scroll({
                let toasts = self.clone();
                move |event, _, cx| {
                    if toasts.scrolled(&id, &directions, event, cx) {
                        cx.stop_propagation();
                    }
                }
            })
    }

    /// Covers the stack and the gaps between its toasts without blocking them.
    fn sensor(&self) -> impl IntoElement {
        let toasts = self.clone();
        let place = |bounds, window: &mut Window, _: &mut App| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            toasts.listen(&hitbox, window);
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }
}
