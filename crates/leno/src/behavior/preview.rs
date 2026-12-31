// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/preview.md")]

#[cfg(test)]
mod tests;

use crate::{Point, Rect, behavior::hover::safe::within};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Hover,
    Navigation,
    Escape,
    FocusOut,
    Press,
    Imperative,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<K> {
    Show(K),
    Hover(Option<K>),
    Navigate(K),
    Clear,
    Choose(Option<K>),
    Activate(K),
    Escape,
    Blur,
    Down { key: K, boxes: Vec<(K, Rect)> },
    Move(Point),
    Up(Point),
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K> {
    Preview(Option<K>, Reason),
    Choose(K),
    Announce(K),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview<K> {
    preview: Option<K>,
    boxes: Option<Vec<(K, Rect)>>,
}

impl<K> Default for Preview<K> {
    fn default() -> Self {
        Self {
            preview: None,
            boxes: None,
        }
    }
}

pub fn message(label: &str) -> String {
    format!("Previewing {label}. Enter to keep it.")
}

impl<K: Clone + PartialEq> Preview<K> {
    pub fn current(&self) -> Option<&K> {
        self.preview.as_ref()
    }

    pub fn dragging(&self) -> bool {
        self.boxes.is_some()
    }

    fn under(&self, point: Point) -> Option<K> {
        self.boxes
            .as_ref()?
            .iter()
            .find(|(_, bounds)| within(*bounds, point))
            .map(|(key, _)| key.clone())
    }

    pub fn on(
        &mut self,
        input: Input<K>,
        selected: Option<&K>,
        enabled: impl Fn(&K) -> bool,
    ) -> Vec<Effect<K>> {
        self.on_checked(input, selected, enabled, |_| true)
    }

    pub fn on_checked(
        &mut self,
        input: Input<K>,
        selected: Option<&K>,
        enabled: impl Fn(&K) -> bool,
        mut accept: impl FnMut(&Effect<K>) -> bool,
    ) -> Vec<Effect<K>> {
        let mut effects = vec![];
        let mut choose = None;
        let (next, reason) = match input {
            Input::Hover(k) => (k, Reason::Hover),
            Input::Show(k) => (Some(k), Reason::Imperative),
            Input::Clear => (None, Reason::Imperative),
            Input::Navigate(k) => (Some(k), Reason::Navigation),
            Input::Escape | Input::Blur | Input::Cancel => {
                self.boxes = None;
                (
                    None,
                    if matches!(input, Input::Escape) {
                        Reason::Escape
                    } else {
                        Reason::FocusOut
                    },
                )
            }
            Input::Down { key, boxes } if !self.dragging() => {
                self.boxes = Some(boxes);
                (Some(key), Reason::Hover)
            }
            Input::Move(at) if self.dragging() => (self.under(at), Reason::Hover),
            Input::Up(at) if self.dragging() => {
                let landed = self.under(at).filter(&enabled);
                self.boxes = None;
                let reason = if landed.is_some() {
                    Reason::Press
                } else {
                    Reason::FocusOut
                };
                choose = landed.filter(|key| Some(key) != selected);
                (None, reason)
            }
            Input::Choose(k) => {
                choose = k.or_else(|| self.preview.clone());
                (None, Reason::Press)
            }
            Input::Activate(k) => {
                choose = Some(self.preview.clone().unwrap_or(k));
                (None, Reason::Press)
            }
            Input::Down { .. } | Input::Move(_) | Input::Up(_) => return effects,
        };
        if let Some(key) = choose {
            if !enabled(&key) {
                return effects;
            }
            let effect = Effect::Choose(key);
            if accept(&effect) {
                effects.push(effect);
            }
        }
        let next = next.filter(|k| enabled(k) && Some(k) != selected);
        if next != self.preview {
            let effect = Effect::Preview(next.clone(), reason);
            if accept(&effect) {
                self.preview = next;
                effects.push(effect);
                if reason == Reason::Navigation
                    && let Some(k) = self.current()
                {
                    effects.push(Effect::Announce(k.clone()));
                }
            }
        }
        effects
    }
}
