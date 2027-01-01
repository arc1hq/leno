//! Give the control a stable key and sorted values. Place each named thumb at
//! its fraction of the track, then pass track and thumb events to Slider::on.
//! Set `inset` to half a thumb when thumbs stop at the track's ends.

#[cfg(test)]
mod tests;

pub use leno::pattern::slider::{Key as Step, Steps};
use leno::pattern::slider::{nearest, travel};
use rune::{Drag, El, Key, KeyEvent, Orientation, Phase, Tx};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Down(f32),
    Grab(usize),
    Move(f32),
    Up,
    Cancel,
    Key(usize, Step),
    Set(usize, f32),
}

#[derive(Clone, Debug)]
pub struct Slider {
    key: String,
    pub steps: Steps,
    pub values: Vec<f32>,
    pub orientation: Orientation,
    pub rtl: bool,
    pub disabled: bool,
    pub read_only: bool,
    /// Space each end of the track keeps free of a thumb's center.
    pub inset: f32,
    held: Option<(usize, Vec<f32>)>,
}

impl Slider {
    pub fn new(key: impl Into<String>, steps: Steps, values: impl Into<Vec<f32>>) -> Self {
        Self {
            key: key.into(),
            steps,
            values: values.into(),
            orientation: Orientation::Horizontal,
            rtl: false,
            disabled: false,
            read_only: false,
            inset: 0.0,
            held: None,
        }
    }

    fn unavailable(&self) -> bool {
        self.disabled || !self.steps.valid() || self.values.iter().any(|v| !v.is_finite())
    }

    pub fn active(&self) -> Option<usize> {
        self.held.as_ref().map(|(at, _)| *at)
    }

    pub fn thumb_key(&self, at: usize) -> String {
        format!("{}-thumb-{at}", self.key)
    }

    pub fn fraction(&self, at: usize) -> Option<f32> {
        let fraction = self.steps.fraction(*self.values.get(at)?);
        Some(if self.reversed() {
            1.0 - fraction
        } else {
            fraction
        })
    }

    fn reversed(&self) -> bool {
        self.orientation == Orientation::Vertical || self.rtl
    }

    fn limit(&self, at: usize, end: Step) -> f32 {
        self.steps
            .key(&self.values, at, end)
            .map_or(self.values[at], |v| v[at])
    }

    /// Returns true when a changed value is committed. Moves update the preview in place.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> bool {
        if self.unavailable() || self.read_only || event == Event::Cancel {
            if let Some((_, original)) = self.held.take() {
                self.values = original;
            }
            return false;
        }
        if self.held.is_some() && matches!(event, Event::Key(..) | Event::Set(..)) {
            return false;
        }
        match event {
            Event::Grab(at) => {
                if at < self.values.len() {
                    self.held = Some((at, self.values.clone()));
                    tx.focus(self.thumb_key(at), false);
                }
            }
            Event::Down(value) => {
                if let Some((at, moved)) = self.steps.press(&self.values, &[], value) {
                    self.held = Some((at, std::mem::replace(&mut self.values, moved)));
                    tx.focus(self.thumb_key(at), false);
                }
            }
            Event::Move(value) => {
                if let Some((at, original)) = &mut self.held {
                    if self.values == *original
                        && let Some(next) = nearest(original, &[], value)
                        && original.get(*at) == original.get(next)
                        && next != *at
                    {
                        *at = next;
                        tx.focus(format!("{}-thumb-{next}", self.key), false);
                    }
                    self.values = self.steps.drag(&self.values, *at, value);
                }
            }
            Event::Up => return self.held.take().is_some_and(|(_, old)| old != self.values),
            Event::Key(at, key) => {
                if let Some(next) = self.steps.key(&self.values, at, key) {
                    self.values = next;
                    return true;
                }
            }
            Event::Set(at, value) => {
                let moved = self.steps.drag(&self.values, at, value);
                if moved != self.values {
                    self.values = moved;
                    return true;
                }
            }
            Event::Cancel => {}
        }
        false
    }
}

pub fn control<S: 'static>(
    element: El,
    slider: &Slider,
    send: impl Fn(&mut S, Event, &mut Tx) + 'static,
) -> El {
    let element = element
        .key(slider.key.clone())
        .role("group")
        .read_only(slider.read_only);
    let disabled = slider.unavailable();
    if disabled || slider.read_only || slider.values.is_empty() {
        return element.disabled(disabled);
    }
    let steps = slider.steps;
    let vertical = slider.orientation == Orientation::Vertical;
    let reverse = slider.reversed();
    let inset = slider.inset;
    // The thumb takes focus. Letting go of it first would close a popover around it.
    let element = element.preserve_focus_on_press(true);
    element.on_drag(move |s: &mut S, drag: &mut Drag, tx| {
        let (p, size) = if vertical {
            (drag.y, drag.h)
        } else {
            (drag.x, drag.w)
        };
        let fraction = travel(p, size, inset);
        let value = steps.moved_by(
            steps.first(),
            if reverse { 1.0 - fraction } else { fraction },
        );
        let event = match drag.phase {
            Phase::Down => Event::Down(value),
            Phase::Move => Event::Move(value),
            Phase::Up if drag.cancelled() => Event::Cancel,
            Phase::Up => Event::Up,
        };
        send(s, event, tx);
    })
}

pub fn thumb<S: 'static>(
    element: El,
    slider: &Slider,
    at: usize,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let Some(&value) = slider.values.get(at) else {
        return element.disabled(true);
    };
    let element = element
        .key(slider.thumb_key(at))
        .role("slider")
        .focusable(true)
        .range_value(
            value.into(),
            slider.limit(at, Step::Home).into(),
            slider.limit(at, Step::End).into(),
        )
        .range_step(slider.steps.increment().into())
        .orientation(slider.orientation)
        .read_only(slider.read_only);
    let disabled = slider.unavailable();
    if disabled || slider.read_only {
        return element.disabled(disabled);
    }
    let rtl = slider.rtl && slider.orientation == Orientation::Horizontal;
    let grab = send.clone();
    let key_name = slider.key.clone();
    let start = [slider.fraction(at).unwrap_or_default(); 2];
    let steps = slider.steps;
    let vertical = slider.orientation == Orientation::Vertical;
    let reversed = slider.reversed();
    let inset = slider.inset;
    let adjust = send.clone();
    let set = send.clone();
    element
        .on_drag(move |s: &mut S, drag, tx| match drag.phase {
            Phase::Down => {
                drag.set_data_xy(start);
                grab(s, Event::Grab(at), tx);
            }
            Phase::Move => {
                let notify = grab.clone();
                move_thumb(drag, tx, (&key_name, inset), move |s, [x, y], tx| {
                    let fraction = if vertical { y } else { x };
                    let value = steps.moved_by(
                        steps.first(),
                        if reversed { 1.0 - fraction } else { fraction },
                    );
                    notify(s, Event::Move(value), tx);
                });
            }
            Phase::Up if drag.cancelled() => grab(s, Event::Cancel, tx),
            Phase::Up => grab(s, Event::Up, tx),
        })
        .on_key_preview(move |s: &mut S, event: &KeyEvent, tx| {
            let Some(key) = key(event, rtl) else {
                return false;
            };
            send(s, Event::Key(at, key), tx);
            true
        })
        .on_step(move |s: &mut S, by, tx| {
            let key = if by > 0 { Step::More } else { Step::Less };
            adjust(s, Event::Key(at, key), tx);
        })
        .on_set_value(move |s: &mut S, value, tx| set(s, Event::Set(at, narrow(value)), tx))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Rune uses f64 for assistive input and Leno uses f32"
)]
pub(crate) fn narrow(value: f64) -> f32 {
    value as f32
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated Rune keys to the host"
)]
pub(crate) fn key(event: &KeyEvent, rtl: bool) -> Option<Step> {
    let mods = event.mods;
    if mods.cmd || mods.ctrl || mods.logo || mods.alt {
        return None;
    }
    let more = match event.key {
        Key::Home => return Some(Step::Home),
        Key::End => return Some(Step::End),
        Key::PageUp => return Some(Step::MoreLarge),
        Key::PageDown => return Some(Step::LessLarge),
        Key::Up => true,
        Key::Down => false,
        Key::Right => !rtl,
        Key::Left => rtl,
        _ => return None,
    };
    Some(match (more, mods.shift) {
        (true, false) => Step::More,
        (false, false) => Step::Less,
        (true, true) => Step::MoreLarge,
        (false, true) => Step::LessLarge,
    })
}

fn move_thumb<S: 'static>(
    drag: &Drag,
    tx: &mut Tx,
    (track, inset): (&str, f32),
    notify: impl FnOnce(&mut S, [f32; 2], &mut Tx) + 'static,
) {
    let [x, y] = drag.data_xy();
    let (dx, dy) = (drag.dx, drag.dy);
    tx.read_layout(track, move |s: &mut S, rect, tx| {
        if let Some([_, _, w, h]) = rect
            && w > 0.0
            && h > 0.0
        {
            let along = |from, by, length| from + travel(by + inset, length, inset);
            notify(s, [along(x, dx, w), along(y, dy, h)], tx);
        }
    });
}
