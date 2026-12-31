use gpui::{
    Anchor, Anchored, Animation, AnimationExt, App, Axis, Bounds, ClickEvent, DispatchPhase, Div,
    FocusHandle, Global, Hitbox, HitboxBehavior, KeyDownEvent, LongPressEvent, MouseButton,
    MouseDownEvent, Pixels, Point, ScrollHandle, SharedString, Size, Stateful, Subscription, Task,
    TouchPhase, Window, anchored, canvas, deferred, div, prelude::*, px,
};
use leno::{
    Ms, Reason,
    behavior::{
        listbox::{Focus, Input, Pointer as Still, Reveal},
        roving::{Arrow, Key, KeyEvent, Modifiers},
    },
    pattern::menu::Opened,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};
use web_time::Instant;

use crate::{
    cover::{Cover, cover},
    held::{forget, is_held, released},
    panels::{MARGIN, attached, room},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    Press,
    Key(Input<usize>),
    Forward(bool),
    Row(usize, Input<usize>),
    Rest(usize, usize),
    Dismiss(Reason),
    /// Open over an area at a point of the window.
    At(Point<Pixels>, Opened),
}

/// Where the first level goes. The rest open beside their row.
#[derive(Clone, Copy)]
pub(crate) enum Place {
    /// Against an edge of the trigger, this far below it and past its sides.
    Trigger {
        rtl: bool,
        gap: f32,
        reach: f32,
    },
    Point {
        at: Point<Pixels>,
        rtl: bool,
    },
}

impl Default for Place {
    fn default() -> Self {
        Self::Trigger {
            rtl: false,
            gap: 4.,
            reach: 0.,
        }
    }
}

impl Place {
    fn beside(self, mut trigger: Bounds<Pixels>) -> Anchored {
        match self {
            Self::Trigger { rtl, gap, reach } => {
                trigger.origin.x -= px(reach);
                trigger.size.width += px(reach * 2.);
                let edge = if rtl {
                    Anchor::BottomRight
                } else {
                    Anchor::BottomLeft
                };
                attached(trigger, edge, px(gap))
            }
            Self::Point { at, rtl } => {
                let corner = if rtl {
                    Anchor::BottomLeft
                } else {
                    Anchor::BottomRight
                };
                anchored()
                    .attach(Bounds::new(at, Size::default()), corner)
                    .anchor(
                        corner
                            .other_side_along(Axis::Horizontal)
                            .other_side_along(Axis::Vertical),
                    )
                    .snap_to_window_with_margin(MARGIN)
            }
        }
    }
}

type Handler = dyn Fn(Event, &mut Window, &mut App);
pub(crate) type SendEvent = Rc<Handler>;

/// The height of a select's list, and the least a menu gets beside its trigger.
const SHORT: Pixels = px(240.);

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Target {
    Menu,
    Select,
}

pub(crate) struct Host {
    target: Target,
    pub id: SharedString,
    pub focus: FocusHandle,
    origin: Instant,
    bounds: Cell<Bounds<Pixels>>,
    scrolls: RefCell<Vec<ScrollHandle>>,
    cover: RefCell<Option<Cover>>,
    blur: RefCell<Option<Subscription>>,
    pub place: Cell<Place>,
    /// Whether the trigger is in the Tab order.
    pub stop: Cell<bool>,
    /// Where focus goes once a menu over an area closes.
    back: RefCell<Option<FocusHandle>>,
    hover: Cell<Option<(usize, usize)>>,
    still: RefCell<Still>,
    waiting: RefCell<Option<Task<()>>>,
    handler: RefCell<Option<Weak<Handler>>>,
    /// Closes the model once no element is left to hear it.
    shut: Box<dyn Fn()>,
}

/// The area that last took focus for its menu.
#[derive(Default)]
struct Taken(Weak<Host>);

impl Global for Taken {}

impl Host {
    pub fn new(
        id: impl Into<SharedString>,
        target: Target,
        shut: impl Fn() + 'static,
        cx: &App,
    ) -> Self {
        Self {
            target,
            id: id.into(),
            focus: cx.focus_handle().tab_stop(true),
            origin: cx.background_executor().now(),
            bounds: Cell::default(),
            scrolls: RefCell::default(),
            cover: RefCell::default(),
            blur: RefCell::default(),
            place: Cell::default(),
            stop: Cell::new(true),
            back: RefCell::default(),
            hover: Cell::default(),
            still: RefCell::default(),
            waiting: RefCell::default(),
            handler: RefCell::default(),
            shut: Box::new(shut),
        }
    }

    pub fn now(&self, cx: &App) -> Ms {
        Ms::secs(
            cx.background_executor()
                .now()
                .duration_since(self.origin)
                .as_secs_f64(),
        )
    }

    fn clear_hover(&self) {
        self.hover.set(None);
        self.waiting.borrow_mut().take();
    }

    /// Take the pointer's place as its rest, when a list opens under it.
    pub fn rest(&self, window: &Window) {
        let at = window.mouse_position().map(f32::from);
        let mut still = Still::default();
        still.report([at.x, at.y]);
        self.still.replace(still);
    }

    pub fn reset(&self) {
        self.clear_hover();
        self.scrolls.borrow_mut().clear();
        self.cover.borrow_mut().take();
        self.blur.borrow_mut().take();
        self.handler.borrow_mut().take();
    }

    pub fn close_children(&self, depth: usize) {
        self.scrolls.borrow_mut().truncate(depth + 1);
        if self.hover.get().is_some_and(|(level, _)| level > depth) {
            self.clear_hover();
        }
    }

    pub fn submenu_bounds(&self) -> Vec<leno::Rect> {
        self.scrolls
            .borrow()
            .iter()
            .skip(1)
            .map(|scroll| {
                let bounds = scroll.bounds();
                [
                    bounds.origin.x.into(),
                    bounds.origin.y.into(),
                    bounds.size.width.into(),
                    bounds.size.height.into(),
                ]
            })
            .collect()
    }

    fn scroll(&self, depth: usize) -> ScrollHandle {
        let mut levels = self.scrolls.borrow_mut();
        if depth >= levels.len() {
            levels.resize_with(depth + 1, ScrollHandle::new);
        }
        levels[depth].clone()
    }

    pub fn reveal(&self, depth: usize, target: Reveal<usize>) {
        let scroll = self.scroll(depth);
        match target {
            Reveal::Row(i) => scroll.scroll_to_item(i),
            // From below, the label is already in view over the row.
            Reveal::Head(i) => {
                let above =
                    |row: Bounds<Pixels>| row.top() + scroll.offset().y < scroll.bounds().top();
                let head = i.checked_sub(1);
                let head = head.filter(|&at| scroll.bounds_for_item(at).is_some_and(above));
                scroll.scroll_to_item(head.unwrap_or(i));
            }
            Reveal::Start => scroll.scroll_to_top_of_item(0),
        }
    }

    fn covers(&self, at: Point<Pixels>) -> bool {
        let scrolls = self.scrolls.borrow();
        scrolls.iter().any(|s| s.bounds().contains(&at))
    }

    pub fn frame(
        self: &Rc<Self>,
        trigger: Stateful<Div>,
        send: &SendEvent,
        enabled: bool,
        open: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let measure = self.clone();
        let root = div().on_children_prepainted(move |bounds, window, _| {
            if let Some(b) = bounds.first()
                && measure.bounds.replace(*b) != *b
                && open
            {
                window.refresh();
            }
        });
        let trigger = trigger
            .debug_selector(|| self.id.to_string())
            .aria_expanded(open);
        if !enabled {
            if self.focus.is_focused(window) {
                window.blur(cx);
            }
            return root.child(trigger.tab_stop(false).aria_description("Disabled"));
        }
        let click = send.clone();
        let focus = self.focus.clone();
        let stop = focus.clone().tab_stop(self.stop.get());
        let mut trigger = self
            .keys(trigger.track_focus(&stop), send, open)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                focus.focus(window, cx);
            })
            .on_click(move |event, window, cx| {
                if !matches!(event, ClickEvent::Keyboard(_)) {
                    click(Event::Press, window, cx);
                }
            });
        if open {
            self.watch(send, window, cx);
            let outside = send.clone();
            let host = self.clone();
            trigger = trigger.on_mouse_down_out(move |event, window, cx| {
                if !host.covers(event.position) {
                    outside(Event::Dismiss(Reason::OutsidePress), window, cx);
                }
            });
        }
        root.child(trigger)
    }

    fn keys(
        self: &Rc<Self>,
        element: Stateful<Div>,
        send: &SendEvent,
        open: bool,
    ) -> Stateful<Div> {
        let (host, send) = (self.clone(), send.clone());
        released(element).on_key_down(move |event, window, cx| {
            if window.default_prevented() {
                return;
            }
            if let Some(input) = key(event, host.target, open, host.now(cx)) {
                host.clear_hover();
                host.still.borrow_mut().still();
                if !is_held(event, cx)
                    || matches!(input, Event::Key(Input::Nav(_) | Input::Type { .. }))
                {
                    send(input, window, cx);
                }
                if event.keystroke.key != "tab" {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }
        })
    }

    /// Keep a panel around an open menu, and close the menu once focus leaves.
    fn watch(self: &Rc<Self>, send: &SendEvent, window: &mut Window, cx: &mut App) {
        if self.cover.borrow().is_none() {
            let host = Rc::downgrade(self);
            let contains = move |at| host.upgrade().is_some_and(|host| host.covers(at));
            self.cover.replace(Some(cover(contains, window, cx)));
        }
        self.handler.replace(Some(Rc::downgrade(send)));
        if self.blur.borrow().is_some() {
            return;
        }
        forget(cx);
        let host = Rc::downgrade(self);
        let blur = window.on_focus_out(&self.focus, cx, move |_, window, cx| {
            let host = host.clone();
            // Focus listeners run inside a draw, where a refresh is lost.
            window.defer(cx, move |window, cx| {
                if let Some(host) = host.upgrade() {
                    host.left(window, cx);
                }
            });
        });
        self.blur.replace(Some(blur));
    }

    fn left(&self, window: &mut Window, cx: &mut App) {
        let closed = self.blur.borrow().is_none();
        if closed || (self.focus.is_rendered(window) && self.focus.contains_focused(window, cx)) {
            return;
        }
        let send = self.handler.borrow().as_ref().and_then(Weak::upgrade);
        if let Some(send) = send {
            send(Event::Dismiss(Reason::FocusOut), window, cx);
        } else {
            (self.shut)();
            self.reset();
        }
    }

    /// Wrap an area that opens its menu where the pointer is.
    pub fn area(
        self: &Rc<Self>,
        area: Stateful<Div>,
        send: &SendEvent,
        enabled: bool,
        open: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let area = area.debug_selector(|| self.id.to_string());
        if !enabled {
            self.give_back(window, cx);
            if self.focus.is_focused(window) {
                window.blur(cx);
            }
            return div().child(area.aria_description("Disabled"));
        }
        if open {
            self.watch(send, window, cx);
        } else {
            self.give_back(window, cx);
        }
        let host = self.clone();
        let opens = send.clone();
        let area = if open {
            self.keys(area, send, true)
        } else {
            released(area).on_key_down(move |event, window, cx| {
                if window.default_prevented() || !opens_area(event) {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                if !event.is_held {
                    host.take_focus(window, cx);
                    opens(Event::At(host.corner(), Opened::First), window, cx);
                }
            })
        };
        let press = self.clone();
        let opens = send.clone();
        let area = area
            .track_focus(&self.focus)
            .on_any_mouse_down(move |event, window, cx| {
                // Content that took focus on this press has prevented the default.
                if !asks_for_menu(event, cx) {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                press.take_focus(window, cx);
                opens(Event::At(event.position, Opened::Pointer), window, cx);
            });
        let (host, send) = (self.clone(), send.clone());
        let presses = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox: Hitbox, window, _| {
                if open {
                    outside(&host, &send, window);
                }
                long_press(host, send, hitbox, window);
            },
        );
        let measure = self.clone();
        // An area inside this one hears a press first.
        div()
            .relative()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(area) = bounds.get(1) {
                    measure.bounds.set(*area);
                }
            })
            .child(presses.absolute().inset_0())
            .child(area)
    }

    /// The corner a menu opened from the keyboard starts at.
    fn corner(&self) -> Point<Pixels> {
        let bounds = self.bounds.get();
        let rtl = match self.place.get() {
            Place::Trigger { rtl, .. } | Place::Point { rtl, .. } => rtl,
        };
        if rtl {
            bounds.top_right()
        } else {
            bounds.origin
        }
    }

    /// Move focus to the area for the menu's keys, and remember where it was.
    fn take_focus(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        if self.focus.is_focused(window) {
            return;
        }
        // An area whose menu this press closes hands over what it would return to.
        let last = cx.default_global::<Taken>().0.upgrade();
        let last = last.filter(|last| last.focus.is_focused(window));
        let back = last.and_then(|last| last.back.take());
        self.back.replace(back.or_else(|| window.focused(cx)));
        cx.set_global(Taken(Rc::downgrade(self)));
        self.focus.focus(window, cx);
    }

    /// Return focus from the area, unless something else took it.
    pub fn give_back(&self, window: &mut Window, cx: &mut App) {
        if let Some(back) = self.back.take()
            && self.focus.is_focused(window)
        {
            back.focus(window, cx);
        }
    }

    pub fn row(
        self: &Rc<Self>,
        element: Stateful<Div>,
        send: &SendEvent,
        depth: usize,
        index: usize,
        delay: Option<Ms>,
    ) -> Stateful<Div> {
        let click = send.clone();
        let pointer = send.clone();
        let host = self.clone();
        let (leave, left) = (send.clone(), self.clone());
        element
            .tab_stop(false)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                click(Event::Row(depth, Input::Press(index)), window, cx);
            })
            .on_hover(move |&inside, window, cx| {
                if !inside && left.hover.get() == Some((depth, index)) {
                    left.clear_hover();
                    leave(Event::Row(depth, Input::Leave), window, cx);
                }
            })
            // A row that arrives under a resting pointer stays as it is.
            .on_mouse_move(move |event, window, cx| {
                let at = event.position.map(f32::from);
                if !host.still.borrow_mut().report([at.x, at.y])
                    || host.hover.get() == Some((depth, index))
                {
                    return;
                }
                if let Some((prior, _)) = host.hover.replace(Some((depth, index))) {
                    pointer(Event::Row(prior, Input::Leave), window, cx);
                }
                pointer(Event::Row(depth, Input::Point(index)), window, cx);
                host.waiting.replace(delay.map(|delay| {
                    let host = Rc::downgrade(&host);
                    let timer = cx.background_executor().timer(delay.into());
                    window.spawn(cx, async move |cx| {
                        timer.await;
                        let Some(rest) = host.upgrade().and_then(|host| {
                            host.handler.borrow().as_ref().and_then(Weak::upgrade)
                        }) else {
                            return;
                        };
                        let _ = cx.update(|window, cx| {
                            rest(Event::Rest(depth, index), window, cx);
                        });
                    })
                }));
            })
    }

    pub fn panel(
        &self,
        content: Stateful<Div>,
        parent: Option<(usize, usize, bool)>,
        entrance: Duration,
        window: &Window,
    ) -> impl IntoElement + use<> {
        let (depth, placement) = if let Some((depth, index, rtl)) = parent {
            let parent = self.scroll(depth);
            let mut row = parent
                .bounds_for_item(index)
                .unwrap_or_else(|| parent.bounds());
            row.origin += parent.offset();
            let edge = if rtl {
                Anchor::TopLeft
            } else {
                Anchor::TopRight
            };
            let placement = anchored()
                .attach(row, edge)
                .anchor(edge.other_side_along(Axis::Horizontal))
                .snap_to_window_with_margin(MARGIN);
            (depth + 1, placement)
        } else {
            (0, self.place.get().beside(self.bounds.get()))
        };
        let viewport = window.viewport_size();
        let most = (viewport.height - px(16.)).max(px(1.));
        let height = match (self.target, depth, self.place.get()) {
            (Target::Select, ..) => SHORT,
            // Its trigger stays in view.
            (Target::Menu, 0, Place::Trigger { gap, .. }) => {
                let edge = Anchor::BottomCenter;
                room(self.bounds.get(), edge, px(gap), viewport)
                    .height
                    .max(SHORT)
            }
            (Target::Menu, ..) => most,
        };
        let list = content
            .flex()
            .flex_col()
            .occlude()
            .max_h(height.min(most))
            .max_w((viewport.width - px(16.)).max(px(1.)))
            .overflow_y_scroll()
            .track_scroll(&self.scroll(depth))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            });
        let list = if entrance.is_zero() {
            list.into_any_element()
        } else {
            let fade = Animation::new(entrance).with_easing(|t| 1. - (1. - t).powi(3));
            list.with_animation((self.id.clone(), depth), fade, |list, opacity| {
                list.opacity(opacity)
            })
            .into_any_element()
        };
        deferred(placement.child(list)).priority(100 + depth)
    }
}

fn key(event: &KeyDownEvent, target: Target, open: bool, now: Ms) -> Option<Event> {
    let stroke = &event.keystroke;
    let mods = stroke.modifiers;
    let command = mods.control || mods.platform;
    if mods.alt || mods.function || (command && target == Target::Menu) {
        return None;
    }
    let key = match stroke.key.as_str() {
        "down" => Key::Arrow(Arrow::Down),
        "up" => Key::Arrow(Arrow::Up),
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" if open => Key::PageUp,
        "pagedown" if open => Key::PageDown,
        _ => Key::Other,
    };
    if let Some(nav) = Focus::Real.navigation(KeyEvent {
        modifiers: Modifiers {
            command,
            shift: mods.shift,
            alt: mods.alt,
        },
        ..KeyEvent::new(key)
    }) {
        return Some(Event::Key(Input::Nav(nav)));
    }
    if command {
        return None;
    }
    Some(match stroke.key.as_str() {
        "enter" => Event::Key(Input::Activate),
        "space" => Event::Key(Input::Space { now }),
        "tab" if open => Event::Dismiss(Reason::FocusOut),
        "escape" if open => Event::Dismiss(Reason::EscapeKey),
        "left" | "right" if open && target == Target::Menu => Event::Forward(stroke.key == "right"),
        _ if !open && target == Target::Menu => return None,
        text => {
            let mut chars = stroke.key_char.as_deref().unwrap_or(text).chars();
            let c = chars.next()?;
            if chars.next().is_some() || c.is_control() {
                return None;
            }
            Event::Key(Input::Type { c, now })
        }
    })
}

/// Whether a key asks for the menu of the focused area.
fn opens_area(event: &KeyDownEvent) -> bool {
    let stroke = &event.keystroke;
    let mods = stroke.modifiers;
    let plain = !mods.control && !mods.alt && !mods.platform;
    match stroke.key.as_str() {
        "menu" | "contextmenu" => plain && !mods.shift,
        "f10" => plain && mods.shift,
        _ => false,
    }
}

/// A right click, or a click with Control held on a Mac.
fn asks_for_menu(event: &MouseDownEvent, cx: &App) -> bool {
    let mods = event.modifiers;
    match event.button {
        MouseButton::Right => true,
        MouseButton::Left => {
            mods.control && !mods.alt && !mods.platform && cx.platform_info().is_mac()
        }
        MouseButton::Middle | MouseButton::Navigate(_) => false,
    }
}

/// Close an open menu on a press outside it, before that press acts.
fn outside(host: &Rc<Host>, send: &SendEvent, window: &mut Window) {
    let (touched, close) = (host.clone(), send.clone());
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        let at = event.start_position;
        if phase == DispatchPhase::Capture
            && event.phase == TouchPhase::Started
            && !touched.covers(at)
        {
            unless_moved(&touched, &close, at, window, cx);
        }
    });
    let (host, send) = (host.clone(), send.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture
            || window.has_active_prompt()
            || host.covers(event.position)
        {
            return;
        }
        let moves = asks_for_menu(event, cx) && host.bounds.get().contains(&event.position);
        if moves {
            unless_moved(&host, &send, event.position, window, cx);
        } else {
            send(Event::Dismiss(Reason::OutsidePress), window, cx);
        }
    });
}

/// Close the menu unless this press opens it again. An area inside this one may
/// take the press for its own menu.
fn unless_moved(
    host: &Rc<Host>,
    send: &SendEvent,
    at: Point<Pixels>,
    window: &Window,
    cx: &mut App,
) {
    let (host, send) = (host.clone(), send.clone());
    window.defer(cx, move |window, cx| {
        if !matches!(host.place.get(), Place::Point { at: to, .. } if to == at) {
            send(Event::Dismiss(Reason::OutsidePress), window, cx);
        }
    });
}

/// A touch may follow a key, which ends hover, so this asks what is on top.
fn long_press(host: Rc<Host>, send: SendEvent, hitbox: Hitbox, window: &mut Window) {
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || event.phase != TouchPhase::Started
            || window.default_prevented()
            || !hitbox.should_handle_scroll(window)
            || !host.bounds.get().contains(&event.start_position)
        {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        host.take_focus(window, cx);
        send(Event::At(event.start_position, Opened::Pointer), window, cx);
    });
}
