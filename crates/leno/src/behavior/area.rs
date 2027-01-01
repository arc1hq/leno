// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/area.md")]

#[cfg(test)]
mod tests;

pub use super::roving::{Arrow, Key, KeyEvent};
pub use crate::pattern::slider::Steps;
use crate::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    TrackPress,
    Drag,
    StepKey,
    Imperative,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Set(Point),
    Down {
        at: Point,
        bounds: Rect,
    },
    Move {
        at: Point,
        bounds: Rect,
    },
    Up,
    /// Give up the drag and go back to the value it started from.
    Cancel,
    Key(KeyEvent),
    Disabled(bool),
    Dispose,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    FocusThumb,
    Changed(Point, Reason),
    Commit(Point, Reason),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: Steps,
    pub y: Steps,
    pub rtl: bool,
    value: Point,
    /// What moved the value last, and where the drag started.
    drag: Option<(Reason, Point)>,
    disabled: bool,
}

impl Default for Area {
    fn default() -> Self {
        let axis = Steps::new(0.0, 1.0, 0.01);
        Self::new([0.0; 2], axis, axis)
    }
}

impl Area {
    pub fn new(value: Point, x: Steps, y: Steps) -> Self {
        Self {
            value: [x.snap(value[0]), y.snap(value[1])],
            x,
            y,
            rtl: false,
            drag: None,
            disabled: false,
        }
    }

    pub fn value(&self) -> Point {
        self.value
    }

    pub fn disabled(&self) -> bool {
        self.disabled
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn fractions(&self) -> Point {
        [
            self.x.fraction(self.value[0]),
            self.y.fraction(self.value[1]),
        ]
    }

    pub fn thumb(&self, [x, y, w, h]: Rect) -> Point {
        let [fx, fy] = self.fractions();
        [
            x + w * if self.rtl { 1.0 - fx } else { fx },
            y + h * (1.0 - fy),
        ]
    }

    pub fn value_text(&self, x: &str, y: &str) -> String {
        let [fx, fy] = self.fractions();
        format!(
            "{x} {}%, {y} {}%",
            (fx * 100.0).round(),
            (fy * 100.0).round()
        )
    }

    fn at(&self, point: Point, [x, y, w, h]: Rect) -> Point {
        let fraction = if w > 0.0 { (point[0] - x) / w } else { 0.0 };
        let fy = if h > 0.0 {
            1.0 - (point[1] - y) / h
        } else {
            0.0
        };
        [
            self.x.at(if self.rtl { 1.0 - fraction } else { fraction }),
            self.y.at(fy),
        ]
    }

    fn step(&self, event: KeyEvent) -> Point {
        let [mut x, mut y] = self.value;
        let by = if event.modifiers.shift { 10 } else { 1 };
        match event.key {
            Key::Arrow(arrow) => match arrow.inline(self.rtl || event.rtl) {
                Arrow::Left => x = self.x.by(x, -by),
                Arrow::Right => x = self.x.by(x, by),
                Arrow::Up => y = self.y.by(y, by),
                Arrow::Down => y = self.y.by(y, -by),
            },
            Key::PageUp | Key::PageDown => {
                let amount = if event.key == Key::PageUp { 0.1 } else { -0.1 };
                y = self.y.snap(self.y.moved_by(y, amount));
            }
            Key::Home => x = self.x.first(),
            Key::End => x = self.x.last(),
            Key::Other => {}
        }
        [x, y]
    }

    pub fn on(&mut self, input: Input) -> Vec<Effect> {
        self.on_checked(input, |_, _| true)
    }

    pub fn on_checked(
        &mut self,
        input: Input,
        approve: impl FnOnce(Point, Reason) -> bool,
    ) -> Vec<Effect> {
        let mut effects = vec![];
        let (next, reason) = match input {
            Input::Set([x, y]) => ([self.x.snap(x), self.y.snap(y)], Reason::Imperative),
            Input::Down { at, bounds } if !self.disabled && !self.dragging() => {
                self.drag = Some((Reason::TrackPress, self.value));
                (self.at(at, bounds), Reason::TrackPress)
            }
            Input::Move { at, bounds } if self.dragging() => (self.at(at, bounds), Reason::Drag),
            Input::Key(event) if !self.disabled && !event.ignored() && !event.modifiers.command => {
                (self.step(event), Reason::StepKey)
            }
            Input::Disabled(disabled) => {
                self.disabled = disabled;
                return if disabled {
                    self.on(Input::Up)
                } else {
                    effects
                };
            }
            Input::Up => {
                if let Some((reason, _)) = self.drag.take() {
                    effects.push(Effect::Commit(self.value, reason));
                }
                return effects;
            }
            Input::Cancel => {
                if let Some((reason, origin)) = self.drag.take()
                    && !self.value.eq(&origin)
                {
                    self.value = origin;
                    effects.push(Effect::Changed(origin, reason));
                }
                return effects;
            }
            Input::Dispose => {
                self.drag = None;
                return effects;
            }
            Input::Down { .. } | Input::Move { .. } | Input::Key(_) => return effects,
        };
        if !next.eq(&self.value) && approve(next, reason) {
            self.value = next;
            effects.push(Effect::Changed(next, reason));
            match reason {
                Reason::Drag => {
                    if let Some((last, _)) = &mut self.drag {
                        *last = reason;
                    }
                }
                Reason::StepKey => effects.push(Effect::Commit(next, reason)),
                Reason::TrackPress | Reason::Imperative => {}
            }
        }
        if reason == Reason::TrackPress {
            effects.push(Effect::FocusThumb);
        }
        effects
    }
}
