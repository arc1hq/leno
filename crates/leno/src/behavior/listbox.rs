// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/listbox.md")]

mod filtering;
mod interaction;

pub use filtering::{Filter, Filtered, SelectAll};
pub use interaction::{Activation, Edge, Event, Focus, FocusTarget, Highlight, Policy, Update};

#[cfg(test)]
mod tests;

use crate::behavior::collection::Collection;
use crate::behavior::roving::{self, Nav, Rove};
use crate::behavior::typeahead::Typeahead;
use crate::{Ms, Point};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input<K> {
    Nav(Nav),
    Type { c: char, now: Ms },
    Space { now: Ms },
    Point(K),
    Leave,
    Press(K),
    Activate,
    Light(K),
    Reset,
    Show,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K> {
    Reveal(Reveal<K>),
    Activate(K),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal<K> {
    Start,
    Head(K),
    Row(K),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listbox<K> {
    lit: Option<K>,
    pointed: bool,
    typeahead: Typeahead,
    rove: Rove,
    keeps_one_lit: bool,
    focus: Focus,
    placed: Option<Edge>,
}

impl<K: Clone + PartialEq> Listbox<K> {
    pub fn looping() -> Self {
        Self::ends(true)
    }

    pub fn stopping() -> Self {
        Self::ends(false)
    }

    fn ends(looping: bool) -> Self {
        Self {
            lit: None,
            pointed: false,
            typeahead: Typeahead::default(),
            rove: Rove {
                looping,
                ..Rove::default()
            },
            keeps_one_lit: false,
            focus: Focus::Real,
            placed: None,
        }
    }

    #[must_use]
    pub fn keeps_one_lit(mut self) -> Self {
        self.keeps_one_lit = true;
        self
    }

    pub fn lit<'r>(&self, rows: &'r Collection<'_, K>) -> Option<&'r K> {
        rows.key(self.at(rows)?)
    }

    pub fn held(&self) -> Option<&K> {
        self.lit.as_ref()
    }

    pub fn set_lit(&mut self, key: K) {
        self.typeahead.reset();
        self.hold(Some(key));
    }

    pub fn hold(&mut self, key: Option<K>) {
        self.placed = None;
        self.lit = key;
        self.pointed = false;
    }

    pub fn pointed(&self) -> bool {
        self.pointed
    }

    pub fn typing(&self, now: Ms) -> bool {
        self.typeahead.running(now)
    }

    pub fn on(&mut self, input: Input<K>, rows: &Collection<'_, K>) -> Vec<Effect<K>> {
        if self.focus == Focus::Virtual && matches!(input, Input::Type { .. } | Input::Space { .. })
        {
            return Vec::new();
        }
        if let Input::Light(key) = &input
            && rows.reaches(key).is_none()
        {
            return Vec::new();
        }
        if !matches!(input, Input::Show | Input::Activate) {
            self.placed = None;
        }
        let at = self.at(rows);
        match input {
            Input::Nav(nav) => self.go(roving::step(rows, at, nav, self.rove), rows),
            Input::Type { c, now } => {
                let found = self.typeahead.key(c, now, &rows.labels(), at);
                self.go(found, rows)
            }
            Input::Space { now } if self.typeahead.running(now) => {
                let effects = self.on(Input::Type { c: ' ', now }, rows);
                if effects.is_empty() {
                    self.typeahead.reset();
                    return self.on(Input::Activate, rows);
                }
                effects
            }
            Input::Space { .. } => self.on(Input::Activate, rows),
            Input::Point(key) => {
                if let Some(to) = rows.reaches(&key) {
                    self.lit = rows.key(to).cloned();
                    self.pointed = true;
                }
                Vec::new()
            }
            Input::Leave => {
                if self.pointed && !self.keeps_one_lit {
                    self.lit = None;
                }
                Vec::new()
            }
            Input::Press(key) => {
                let Some(to) = rows.reaches(&key) else {
                    return Vec::new();
                };
                self.lit = rows.key(to).cloned();
                self.pointed = true;
                vec![Effect::Activate(key)]
            }
            Input::Activate => {
                let lit = at.and_then(|at| rows.key(at)).cloned();
                lit.map(Effect::Activate).into_iter().collect()
            }
            Input::Light(key) => {
                self.set_lit(key);
                self.reveal(rows).map(Effect::Reveal).into_iter().collect()
            }
            Input::Reset => {
                self.typeahead.reset();
                self.lit = None;
                self.pointed = false;
                vec![Effect::Reveal(Reveal::Start)]
            }
            Input::Show => self.reveal(rows).map(Effect::Reveal).into_iter().collect(),
        }
    }

    fn at(&self, rows: &Collection<'_, K>) -> Option<usize> {
        let held = self.lit.as_ref().and_then(|key| rows.reaches(key));
        held.or_else(|| rows.first().filter(|_| self.keeps_one_lit))
    }

    fn go(&mut self, to: Option<usize>, rows: &Collection<'_, K>) -> Vec<Effect<K>> {
        let Some(to) = to else {
            return Vec::new();
        };
        self.pointed = false;
        self.lit = rows.key(to).cloned();
        self.reveal(rows).map(Effect::Reveal).into_iter().collect()
    }

    fn reveal(&self, rows: &Collection<'_, K>) -> Option<Reveal<K>> {
        reveal(rows, self.at(rows)?)
    }
}

pub fn reveal<K: Clone>(rows: &Collection<'_, K>, at: usize) -> Option<Reveal<K>> {
    if !rows.reachable(at) {
        return None;
    }
    if Some(at) == rows.first() {
        return Some(Reveal::Start);
    }
    let key = rows.key(at).cloned()?;
    Some(if rows.leads(at) {
        Reveal::Head(key)
    } else {
        Reveal::Row(key)
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    at: Option<[u32; 2]>,
    moved: bool,
}

impl Pointer {
    pub fn report(&mut self, at: Point) -> bool {
        let at = at.map(f32::to_bits);
        if self.at != Some(at) {
            self.moved = self.at.is_some();
            self.at = Some(at);
        }
        self.moved
    }

    pub fn still(&mut self) {
        self.moved = false;
    }
}
