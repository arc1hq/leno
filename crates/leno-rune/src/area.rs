//! One thumb that moves on two axes, such as saturation and brightness, or pan
//! and gain. Keep an [`Area`] in application state and pass every [`Event`] to
//! [`Area::on`]. Bind the surface with [`control`], and center a [`thumb`] on
//! [`Area::position`].

#[cfg(test)]
mod tests;

use leno::behavior::area::{Area as Model, Arrow, Effect, Input, Key as Press};
use rune::{Drag, El, Key, KeyEvent, Phase, Tx};

pub use leno::behavior::area::KeyEvent as Stroke;
pub use leno::pattern::slider::Steps;

/// Points are fractions of the surface, from its left and its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Down([f32; 2]),
    Move([f32; 2]),
    Up,
    Cancel,
    Key(Stroke),
    /// Set the horizontal value, as assistive technology does.
    Set(f32),
}

const UNIT: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

#[derive(Clone, Debug)]
pub struct Area {
    key: String,
    model: Model,
    pub rtl: bool,
    pub disabled: bool,
    pub read_only: bool,
    /// The value before the drag.
    original: Option<[f32; 2]>,
}

impl Area {
    /// `value` is the horizontal and the vertical number. The first grows to
    /// the right and the second upward.
    pub fn new(key: impl Into<String>, value: [f32; 2], x: Steps, y: Steps) -> Self {
        Self {
            key: key.into(),
            model: Model::new(value, x, y),
            rtl: false,
            disabled: false,
            read_only: false,
            original: None,
        }
    }

    pub fn value(&self) -> [f32; 2] {
        self.model.value()
    }

    /// Replace the value, such as to refuse or adjust a change. A drag goes on.
    pub fn set(&mut self, value: [f32; 2]) {
        self.model.on(Input::Set(value));
    }

    /// The range of each axis.
    pub fn steps(&self) -> [Steps; 2] {
        [self.model.x, self.model.y]
    }

    pub fn dragging(&self) -> bool {
        self.original.is_some()
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn thumb_key(&self) -> String {
        format!("{}-thumb", self.key)
    }

    /// Where the thumb's center sits, as fractions from the left and the top.
    pub fn position(&self) -> [f32; 2] {
        let mut model = self.model;
        model.rtl = self.rtl;
        model.thumb(UNIT)
    }

    fn unavailable(&self) -> bool {
        self.disabled || !self.model.x.valid() || !self.model.y.valid()
    }

    fn cancel(&mut self) {
        if let Some(original) = self.original.take() {
            self.model.on(Input::Dispose);
            self.set(original);
        }
    }

    /// Returns true when a changed value is committed. Moves update the value in place.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> bool {
        if self.unavailable() || self.read_only {
            self.cancel();
            return false;
        }
        self.model.rtl = self.rtl;
        let before = self.value();
        let input = match event {
            Event::Down(at) => {
                self.original.get_or_insert(before);
                Input::Down { at, bounds: UNIT }
            }
            Event::Move(at) => Input::Move { at, bounds: UNIT },
            Event::Up => {
                self.model.on(Input::Up);
                let original = self.original.take();
                return original.is_some_and(|original| !original.eq(&before));
            }
            Event::Cancel => {
                self.cancel();
                return false;
            }
            Event::Key(_) | Event::Set(_) if self.dragging() => return false,
            Event::Key(stroke) => Input::Key(stroke),
            Event::Set(x) => Input::Set([x, before[1]]),
        };
        for effect in self.model.on(input) {
            match effect {
                Effect::FocusThumb => tx.focus(self.thumb_key(), false),
                Effect::Changed(..) | Effect::Commit(..) => {}
            }
        }
        !self.dragging() && !self.value().eq(&before)
    }
}

/// Bind the pressable surface. Give it an accessible name.
pub fn control<S: 'static>(
    element: El,
    area: &Area,
    send: impl Fn(&mut S, Event, &mut Tx) + 'static,
) -> El {
    let element = element
        .key(area.key.clone())
        .role("group")
        .read_only(area.read_only);
    let disabled = area.unavailable();
    if disabled || area.read_only {
        return element.disabled(disabled);
    }
    // The thumb takes focus. Letting go of it first would close a popover around it.
    let element = element.preserve_focus_on_press(true);
    element.on_drag(move |s: &mut S, drag: &mut Drag, tx| {
        let at = [along(drag.x, drag.w), along(drag.y, drag.h)];
        let event = match drag.phase {
            Phase::Down => Event::Down(at),
            Phase::Move => Event::Move(at),
            Phase::Up if drag.cancelled() => Event::Cancel,
            Phase::Up => Event::Up,
        };
        send(s, event, tx);
    })
}

/// Bind the thumb, the one focus stop. Put it inside the surface and give it an
/// accessible name. `text` says both numbers, because assistive technology
/// reads and steps only the horizontal one.
pub fn thumb<S: 'static>(
    element: El,
    area: &Area,
    text: impl Into<String>,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let [x, _] = area.steps();
    let element = element
        .key(area.thumb_key())
        .role("slider")
        .focusable(true)
        .range_value(area.value()[0].into(), x.first().into(), x.last().into())
        .range_step(x.increment().into())
        .a11y_value(text)
        .read_only(area.read_only);
    let disabled = area.unavailable();
    if disabled || area.read_only {
        return element.disabled(disabled);
    }
    let (rtl, step, set) = (area.rtl, send.clone(), send.clone());
    let (pull, surface) = (send.clone(), area.key.clone());
    element
        // The thumb reaches past the surface, where only the thumb hears a press.
        .on_drag(move |_: &mut S, drag: &mut Drag, tx| {
            let (phase, cancelled) = (drag.phase, drag.cancelled());
            let (point, send) = (drag.window_point(), pull.clone());
            // Every phase waits for the layout, so they stay in order.
            tx.read_layout(surface.as_str(), move |s: &mut S, rect, tx| {
                let [x, y, w, h] = rect.unwrap_or_default();
                let at = [along(point[0] - x, w), along(point[1] - y, h)];
                let event = match phase {
                    Phase::Up if cancelled || rect.is_none() => Event::Cancel,
                    Phase::Up => Event::Up,
                    Phase::Down | Phase::Move if rect.is_none() => return,
                    Phase::Down => Event::Down(at),
                    Phase::Move => Event::Move(at),
                };
                send(s, event, tx);
            });
        })
        .on_key_preview(move |s: &mut S, event: &KeyEvent, tx| {
            let Some(stroke) = stroke(event) else {
                return false;
            };
            send(s, Event::Key(stroke), tx);
            true
        })
        .on_step(move |s: &mut S, by, tx| {
            // More is to the left when the surface is mirrored.
            let arrow = if by > 0 { Arrow::Right } else { Arrow::Left };
            let stroke = Stroke::new(Press::Arrow(arrow.inline(rtl)));
            step(s, Event::Key(stroke), tx);
        })
        .on_set_value(move |s: &mut S, value, tx| set(s, Event::Set(narrow(value)), tx))
}

fn along(at: f32, length: f32) -> f32 {
    if length > 0.0 { at / length } else { 0.0 }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Rune uses f64 for assistive input and Leno uses f32"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated Rune keys to the host"
)]
fn stroke(event: &KeyEvent) -> Option<Stroke> {
    let modifiers = crate::listbox::modifiers(event.mods);
    if modifiers.command || modifiers.alt {
        return None;
    }
    let key = match event.key {
        Key::Left => Press::Arrow(Arrow::Left),
        Key::Right => Press::Arrow(Arrow::Right),
        Key::Up => Press::Arrow(Arrow::Up),
        Key::Down => Press::Arrow(Arrow::Down),
        Key::Home => Press::Home,
        Key::End => Press::End,
        Key::PageUp => Press::PageUp,
        Key::PageDown => Press::PageDown,
        _ => return None,
    };
    let mut stroke = Stroke::new(key);
    stroke.modifiers.shift = modifiers.shift;
    Some(stroke)
}
