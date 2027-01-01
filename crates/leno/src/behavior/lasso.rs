// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/lasso.md")]

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::hash::Hash;

use crate::{Point, Rect, behavior::drag};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft<K> {
    pub rect: Rect,
    pub keys: Vec<K>,
}

#[derive(Clone, Debug, PartialEq)]
struct Session<K> {
    pointer: u64,
    origin: Point,
    start: Point,
    items: Vec<(K, Rect)>,
    base: Vec<K>,
    draft: Option<Draft<K>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lasso<K> {
    session: Option<Session<K>>,
}

impl<K> Default for Lasso<K> {
    fn default() -> Self {
        Self { session: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Move { pointer: u64, at: Point },
    Up(u64),
    Cancel(u64),
    Escape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K> {
    Pass,
    Capture(u64),
    Drawing,
    Cancelled,
    Rejected,
    Click,
    Select(Vec<K>),
}

impl<K: Clone + Eq + Hash> Lasso<K> {
    pub fn begin(
        &mut self,
        pointer: u64,
        origin: Point,
        start: Point,
        items: impl IntoIterator<Item = (K, Rect)>,
        selected: &[K],
        additive: bool,
    ) -> bool {
        if self.session.is_some() {
            return false;
        }
        self.session = Some(Session {
            pointer,
            origin,
            start,
            items: items.into_iter().collect(),
            base: if additive {
                selected.to_vec()
            } else {
                Vec::new()
            },
            draft: None,
        });
        true
    }

    pub fn draft(&self) -> Option<&Draft<K>> {
        self.session.as_ref()?.draft.as_ref()
    }

    /// The items moved by `by`, such as in a view that pans during the drag. The
    /// lasso keeps its start on them. Send [`Input::Move`] next.
    pub fn shift(&mut self, [dx, dy]: Point) {
        if let Some(session) = &mut self.session {
            session.start = [session.start[0] + dx, session.start[1] + dy];
            for (_, rect) in &mut session.items {
                *rect = [rect[0] + dx, rect[1] + dy, rect[2], rect[3]];
            }
        }
    }

    pub fn touches(&self, key: &K) -> bool {
        self.draft().is_some_and(|draft| draft.keys.contains(key))
    }

    pub fn on_if(&mut self, input: Input, accept: impl FnOnce(&[K]) -> bool) -> Effect<K> {
        let effect = self.on(input);
        if let Effect::Select(keys) = &effect
            && !accept(keys)
        {
            return Effect::Rejected;
        }
        effect
    }

    pub fn on(&mut self, input: Input) -> Effect<K> {
        let Some(session) = self.session.as_mut() else {
            return Effect::Pass;
        };
        let pointer = match input {
            Input::Move { pointer, .. } | Input::Up(pointer) | Input::Cancel(pointer) => pointer,
            Input::Escape => session.pointer,
        };
        if pointer != session.pointer {
            return Effect::Pass;
        }
        match input {
            Input::Move { at, .. } => session.draw(at),
            Input::Cancel(_) | Input::Escape => {
                self.session = None;
                Effect::Cancelled
            }
            Input::Up(_) => {
                let draft = session.draft.take();
                self.session = None;
                draft.map_or(Effect::Click, |d| Effect::Select(d.keys))
            }
        }
    }
}

impl<K: Clone + Eq + Hash> Session<K> {
    fn draw(&mut self, at: Point) -> Effect<K> {
        let start = self.draft.is_none();
        if start && !drag::threshold(self.start, at, drag::THRESHOLD) {
            return Effect::Pass;
        }
        let left = at[0].min(self.start[0]);
        let right = at[0].max(self.start[0]);
        let top = at[1].min(self.start[1]);
        let bottom = at[1].max(self.start[1]);
        let hits = self.items.iter().filter_map(|(key, [x, y, w, h])| {
            (left < x + w && right > *x && top < y + h && bottom > *y).then_some(key)
        });
        let mut seen = HashSet::new();
        let keys = self
            .base
            .iter()
            .chain(hits)
            .filter(|&key| seen.insert(key))
            .cloned()
            .collect();
        let rect = [
            left - self.origin[0],
            top - self.origin[1],
            right - left,
            bottom - top,
        ];
        self.draft = Some(Draft { rect, keys });
        if start {
            Effect::Capture(self.pointer)
        } else {
            Effect::Drawing
        }
    }
}
