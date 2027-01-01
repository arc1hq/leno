//! Ports that people link by dragging or with the keyboard. Keep a [`Model`] in
//! the state, bind the area that holds them with [`surface`] and each port with
//! [`port`], and draw [`Model::wire`] in the area.

use std::collections::HashMap;

use leno::{
    Point, Rect,
    behavior::{
        connect::{Connect, Effect, Input as Core, Start},
        roving::Arrow,
    },
    pattern::canvas::Button,
};
use rune::{Cursor, Drag, El, Key, KeyEvent, Tx};

pub use leno::behavior::connect::{Curve, Role};

use crate::gesture::{self, Gesture, Phase, Proposal, arrow, is_space, say};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub key: String,
    pub name: String,
}

impl Port {
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
        }
    }
}

/// The port where a link was started and the one it reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: String,
    pub to: String,
}

/// The link being drawn, relative to the [`surface`].
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub from: String,
    /// The port it would reach.
    pub to: Option<String>,
    pub start: Point,
    pub end: Point,
}

/// What a port or the surface reports. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq)]
pub struct Event(Kind);

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Surface(Point),
    Port(String, Input),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Place(Rect),
    Press(Gesture),
    Confirm,
    Arrow(Arrow),
    Escape,
    Leave,
}

/// The link that people draw between some ports.
#[derive(Clone, Debug, Default)]
pub struct Model {
    core: Connect<String>,
    /// Where each port is in the window.
    places: HashMap<String, Rect>,
    origin: Point,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// The link being drawn.
    pub fn wire(&self) -> Option<Wire> {
        let draft = self.core.draft()?;
        let inside = |[x, y]: Point| [x - self.origin[0], y - self.origin[1]];
        let center = |key: &String| {
            let [x, y, w, h] = self.places.get(key)?;
            Some([x + w / 2.0, y + h / 2.0])
        };
        let end = draft.to.as_ref().and_then(center);
        Some(Wire {
            from: draft.from.clone(),
            to: draft.to.clone(),
            start: inside(center(&draft.from)?),
            end: inside(end.unwrap_or(draft.screen)),
        })
    }

    /// What a port is to the link being drawn.
    pub fn role(&self, key: &str) -> Option<Role> {
        self.core.role(&key.to_owned())
    }

    /// Apply an event. `joins` tells whether a link may go from the first port
    /// to the second. Returns a link to make.
    pub fn on(
        &mut self,
        event: Event,
        ports: &[Port],
        joins: impl Fn(&str, &str) -> bool,
        tx: &mut Tx,
    ) -> Option<Proposal<Link>> {
        tx.instant();
        let (key, input) = match event.0 {
            Kind::Surface(origin) => {
                self.origin = origin;
                return None;
            }
            Kind::Port(key, input) => (key, input),
        };
        if let Input::Place(rect) = input {
            self.places.insert(key, rect);
            return None;
        }
        self.places
            .retain(|key, _| ports.iter().any(|port| &port.key == key));
        let rects: Vec<(String, Rect)> = ports
            .iter()
            .filter_map(|port| Some((port.key.clone(), *self.places.get(&port.key)?)))
            .collect();
        let joins = |from: &String, to: &String| joins(from, to);
        self.core.refresh(&rects, joins);
        let id = gesture::ID;
        let input = match input {
            Input::Place(_) => return None,
            Input::Press(gesture) => match gesture.phase {
                Phase::Down(Button::Middle) => return None,
                Phase::Down(Button::Primary | Button::Touch) => {
                    self.core.cancel();
                    let at = gesture.window;
                    self.core
                        .start(key, Start::Pointer { id, at }, &rects, joins);
                    return None;
                }
                Phase::Move => Core::Move {
                    id,
                    at: gesture.window,
                },
                Phase::Up => Core::Up(id),
                Phase::Cancel => Core::Cancel(id),
                Phase::Escape => Core::Escape,
            },
            Input::Confirm if self.core.active() => Core::Enter,
            Input::Confirm => {
                let started = self.core.start(key.clone(), Start::Keyboard, &rects, joins);
                let words = if matches!(started, Effect::Start(_)) {
                    format!(
                        "Linking from {}. Arrow keys choose where to, Enter links, Escape stops.",
                        name(ports, &key)
                    )
                } else {
                    "Nothing to link to.".to_owned()
                };
                say(words, tx);
                return None;
            }
            Input::Arrow(arrow) => Core::Arrow(arrow),
            Input::Escape | Input::Leave => Core::Escape,
        };
        let stopped = input == Core::Escape;
        match self.core.on(input) {
            Effect::Target(key) => say(name(ports, &key), tx),
            Effect::Cancel { .. } if stopped => say("Cancelled.", tx),
            Effect::Commit { from, to, .. } => {
                let words = format!("{} to {}.", name(ports, &from), name(ports, &to));
                return Some(Proposal::new(Link { from, to }, Some(words)));
            }
            Effect::Cancel { .. }
            | Effect::Pass
            | Effect::Handled
            | Effect::Rejected
            | Effect::Start(_) => {}
        }
        None
    }
}

fn name<'a>(ports: &'a [Port], key: &str) -> &'a str {
    let port = ports.iter().find(|port| port.key == key);
    port.map_or("", |port| &port.name)
}

pub fn port_key(id: &str, key: &str) -> String {
    gesture::inner(id, "port", key)
}

/// Bind the area that the ports are in and the link is drawn in.
pub fn surface<S: 'static>(element: El, send: impl Fn(&mut S, Event, &mut Tx) + 'static) -> El {
    element.on_drawn_layout_tx(move |s: &mut S, [x, y, ..], tx| {
        send(s, Event(Kind::Surface([x, y])), tx);
    })
}

/// Bind a port. Enter starts a link, the arrows choose where to, and Enter makes
/// it.
pub fn port<S: 'static>(
    element: El,
    id: &str,
    port: &Port,
    model: &Model,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let own = port_key(id, &port.key);
    let drawing =
        (model.core.draft()).is_some_and(|draft| draft.from == port.key && draft.pointer.is_none());
    let event = {
        let key = port.key.clone();
        move |input| Event(Kind::Port(key.clone(), input))
    };
    let (place, placed) = (send.clone(), event.clone());
    let (press, pressed, target) = (send.clone(), event.clone(), own.clone());
    let (leave, left) = (send.clone(), event.clone());
    element
        .key(own)
        .role("button")
        .label(port.name.as_str())
        .focusable(true)
        .cursor(Cursor::Crosshair)
        .on_drawn_layout_tx(move |s: &mut S, rect, tx| {
            place(s, placed(Input::Place(rect)), tx);
        })
        .on_drag(move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
            let gesture = Gesture::read(drag, tx);
            if matches!(gesture.phase, Phase::Down(_)) {
                tx.focus(target.clone(), false);
            }
            press(s, pressed(Input::Press(gesture)), tx);
        })
        .chain_on_focus_change(move |s: &mut S, focused, tx| {
            if !focused && drawing {
                leave(s, left(Input::Leave), tx);
            }
        })
        .chain_on_key(move |s: &mut S, key: &KeyEvent, tx| {
            let mods = key.mods;
            if mods.cmd || mods.ctrl || mods.logo || mods.alt {
                return false;
            }
            let confirm = key.key == Key::Enter || is_space(&key.key);
            let input = match arrow(&key.key) {
                _ if confirm => Input::Confirm,
                Some(arrow) if drawing => Input::Arrow(arrow),
                None if drawing && key.key == Key::Escape => Input::Escape,
                Some(_) | None => return drawing && key.key != Key::Tab,
            };
            if !(confirm && tx.key_repeat()) {
                send(s, event(input), tx);
            }
            true
        })
}
