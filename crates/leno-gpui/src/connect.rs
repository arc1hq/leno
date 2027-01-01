//! Ports that people link by dragging or with the keyboard. Keep a
//! [`Connect`] in the view, name the ports with [`Connect::layout`], bind each
//! with [`Connect::port`], and draw [`Connect::wire`].

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Bounds, CursorStyle, Div, FocusHandle, Hitbox, HitboxBehavior, KeyDownEvent, Pixels, Role,
    SharedString, Stateful, Window, canvas, prelude::*,
};
pub use leno::behavior::connect::{Curve, Role as PortRole};
use leno::{
    Point, Rect,
    behavior::connect::{Connect as Core, Effect, Input, Start},
};

use crate::{
    announcer::Announcer,
    movement::Grip,
    pointer::{self, Button, Event, Phase, Take},
    viewport::{arrow, measured},
};

/// Whether a link may go from the first port to the second.
pub type Joins = Rc<dyn Fn(&str, &str) -> bool>;

/// Receives the port where the link was started and the one it reached. Return
/// whether you accept it.
pub type Handler = Rc<dyn Fn(&str, &str, &mut Window, &mut App) -> bool>;

/// The link being drawn, in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub from: String,
    /// The port it would reach.
    pub to: Option<String>,
    pub start: Point,
    pub end: Point,
}

struct Port {
    key: String,
    name: SharedString,
    grip: Grip,
    rect: Cell<Rect>,
}

struct State {
    core: RefCell<Core<String>>,
    ports: RefCell<Vec<Port>>,
    joins: RefCell<Joins>,
    announcer: Announcer,
}

/// A clonable handle to the link that people draw between some ports.
#[derive(Clone)]
pub struct Connect(Rc<State>);

impl Default for Connect {
    fn default() -> Self {
        Self::new()
    }
}

impl Connect {
    pub fn new() -> Self {
        Self(Rc::new(State {
            core: RefCell::default(),
            ports: RefCell::default(),
            joins: RefCell::new(Rc::new(|_, _| true)),
            announcer: Announcer::default(),
        }))
    }

    /// Match the model to the ports of this render, each a key and a name. A
    /// link ends when its port goes away.
    pub fn layout(&self, ports: &[(String, SharedString)], joins: &Joins, cx: &App) {
        let state = &self.0;
        state.joins.replace(joins.clone());
        let mut before = state.ports.take();
        let now = ports.iter().map(|(key, name)| {
            let old = before.iter().position(|port| &port.key == key);
            match old.map(|at| before.swap_remove(at)) {
                Some(port) => Port {
                    name: name.clone(),
                    ..port
                },
                None => Port {
                    key: key.clone(),
                    name: name.clone(),
                    grip: Grip::new(cx),
                    rect: Cell::default(),
                },
            }
        });
        let now = now.collect();
        for gone in before {
            gone.grip.pointer.end();
        }
        state.ports.replace(now);
        self.refresh();
    }

    fn refresh(&self) {
        let rects = self.rects();
        let joins = self.0.joins.borrow().clone();
        let mut core = self.0.core.borrow_mut();
        core.refresh(&rects, |from, to| joins(from, to));
    }

    fn rects(&self) -> Vec<(String, Rect)> {
        let ports = self.0.ports.borrow();
        let rect = |port: &Port| (port.key.clone(), port.rect.get());
        ports.iter().map(rect).collect()
    }

    fn name(&self, key: &str) -> SharedString {
        let ports = self.0.ports.borrow();
        let port = ports.iter().find(|port| port.key == key);
        port.map_or_default(|port| port.name.clone())
    }

    /// The link being drawn. Measured while painting, so read it there.
    pub fn wire(&self) -> Option<Wire> {
        let core = self.0.core.borrow();
        let draft = core.draft()?;
        let ports = self.0.ports.borrow();
        let center = |key: &str| {
            let [x, y, w, h] = ports.iter().find(|port| port.key == key)?.rect.get();
            Some([x + w / 2., y + h / 2.])
        };
        Some(Wire {
            from: draft.from.clone(),
            to: draft.to.clone(),
            start: center(&draft.from)?,
            end: draft.to.as_deref().and_then(center).unwrap_or(draft.screen),
        })
    }

    /// What a port is to the link being drawn.
    pub fn role(&self, key: &str) -> Option<PortRole> {
        self.0.core.borrow().role(&key.to_owned())
    }

    /// The focus of a port.
    pub fn focus_handle(&self, key: &str) -> Option<FocusHandle> {
        let ports = self.0.ports.borrow();
        let port = ports.iter().find(|port| port.key == key)?;
        Some(port.grip.focus.clone())
    }

    /// Bind a port from [`layout`](Self::layout). Enter starts a link, the
    /// arrows choose where to, and Enter makes it.
    pub fn port(
        &self,
        element: Stateful<Div>,
        key: &str,
        on_connect: &Handler,
        window: &mut Window,
    ) -> Stateful<Div> {
        let grip = {
            let ports = self.0.ports.borrow();
            let Some(port) = ports.iter().find(|port| port.key == key) else {
                return element;
            };
            port.grip.clone()
        };
        let drawing = {
            let core = self.0.core.borrow();
            core.draft()
                .is_some_and(|draft| draft.from == key && draft.pointer.is_none())
        };
        if drawing && !grip.focus.is_focused(window) {
            self.0.core.borrow_mut().cancel();
            self.0.announcer.say("Cancelled.", window);
        }
        let speaks = (self.0.ports.borrow().first()).is_some_and(|port| port.key == key);
        let (this, send, own) = (self.clone(), on_connect.clone(), key.to_owned());
        element
            .role(Role::Button)
            .aria_label(self.name(key))
            .track_focus(&grip.focus)
            .on_key_down(move |event, window, cx| {
                if this.key(&own, event, &send, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .child(self.probe(key.to_owned(), grip, on_connect))
            // One port speaks for all of them.
            .children(speaks.then(|| self.0.announcer.node()).flatten())
    }

    fn probe(
        &self,
        key: String,
        Grip { focus, pointer }: Grip,
        on_connect: &Handler,
    ) -> impl IntoElement + use<> {
        let (this, own) = (self.clone(), key.clone());
        let place = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            let ports = this.0.ports.borrow();
            if let Some(port) = ports.iter().find(|port| port.key == own) {
                port.rect.set(measured(bounds));
            }
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let (this, send) = (self.clone(), on_connect.clone());
        let take: Take = Rc::new(move |event, window, cx| {
            if matches!(event.phase, Phase::Down(_)) {
                focus.focus(window, cx);
            }
            this.pointer(&key, event, &send, window, cx)
        });
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            if pointer.is_down() {
                window.set_window_cursor_style(CursorStyle::Crosshair);
            } else {
                window.set_cursor_style(CursorStyle::Crosshair, &hitbox);
            }
            pointer.listen(&hitbox, &take, window);
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    fn start(&self, key: &str, start: Start) -> Effect<String> {
        let (rects, joins) = (self.rects(), self.0.joins.borrow().clone());
        let mut core = self.0.core.borrow_mut();
        core.start(key.to_owned(), start, &rects, |from, to| joins(from, to))
    }

    fn pointer(
        &self,
        key: &str,
        event: Event,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let id = pointer::ID;
        let input = match event.phase {
            Phase::Down(Button::Middle) => return false,
            Phase::Down(Button::Primary | Button::Touch) => {
                self.0.core.borrow_mut().cancel();
                let start = Start::Pointer { id, at: event.at };
                return self.start(key, start) != Effect::Pass;
            }
            Phase::Move => {
                self.refresh();
                Input::Move { id, at: event.at }
            }
            Phase::Up => Input::Up(id),
            Phase::Cancel => Input::Cancel(id),
            Phase::Escape => Input::Escape,
        };
        self.on(input, send, window, cx);
        true
    }

    fn on(&self, input: Input<String>, send: &Handler, window: &mut Window, cx: &mut App) {
        let stopped = matches!(input, Input::Escape | Input::Tab);
        let effect = self.0.core.borrow_mut().on(input);
        window.refresh();
        match effect {
            Effect::Target(key) => self.0.announcer.say(self.name(&key), window),
            Effect::Commit { from, to, .. } => {
                let words = format!("{} to {}.", self.name(&from), self.name(&to));
                if send(&from, &to, window, cx) {
                    self.0.announcer.say(words, window);
                }
            }
            Effect::Cancel { .. } if stopped => self.0.announcer.say("Cancelled.", window),
            Effect::Cancel { .. }
            | Effect::Pass
            | Effect::Handled
            | Effect::Rejected
            | Effect::Start(_) => {}
        }
    }

    fn key(
        &self,
        key: &str,
        event: &KeyDownEvent,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let stroke = &event.keystroke;
        if stroke.modifiers.control || stroke.modifiers.alt || stroke.modifiers.platform {
            return false;
        }
        let pressed = stroke.key.as_str();
        if !self.0.core.borrow().active() {
            if !matches!(pressed, "enter" | "space") || event.is_held {
                return false;
            }
            let words = match self.start(key, Start::Keyboard) {
                Effect::Start(_) => format!(
                    "Linking from {}. Arrow keys choose where to, Enter links, Escape stops.",
                    self.name(key)
                ),
                Effect::Pass
                | Effect::Handled
                | Effect::Rejected
                | Effect::Target(_)
                | Effect::Commit { .. }
                | Effect::Cancel { .. } => "Nothing to link to.".to_owned(),
            };
            self.0.announcer.say(words, window);
            return true;
        }
        self.refresh();
        let input = match pressed {
            "enter" if !event.is_held => Input::Enter,
            "space" if !event.is_held => Input::Space,
            "escape" => Input::Escape,
            // Tab goes on to the next element.
            "tab" => {
                self.on(Input::Tab, send, window, cx);
                return false;
            }
            other => match arrow(other) {
                Some(arrow) => Input::Arrow(arrow),
                None => return true,
            },
        };
        self.on(input, send, window, cx);
        true
    }
}
