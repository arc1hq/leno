// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/disclosure.md")]

use crate::behavior::choice::{self, Choice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Toggle,
    Open,
    Close,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Disclosure {
    open: bool,
}

impl Disclosure {
    pub fn new(open: bool) -> Disclosure {
        Disclosure { open }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn on(&mut self, input: Input) -> bool {
        let was = self.open;
        self.open = match input {
            Input::Toggle => !self.open,
            Input::Open => true,
            Input::Close => false,
        };
        self.open != was
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K> {
    Opened(K),
    Closed(K),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disclosures<K> {
    open: Choice<K>,
}

impl<K: Clone + PartialEq> Default for Disclosures<K> {
    fn default() -> Disclosures<K> {
        Disclosures {
            open: Choice::multiple(Vec::new()),
        }
    }
}

impl<K: Clone + PartialEq> Disclosures<K> {
    pub fn new() -> Disclosures<K> {
        Disclosures::default()
    }

    pub fn single() -> Disclosures<K> {
        Disclosures {
            open: Choice::single(None),
        }
    }

    pub fn is_open<Q: ?Sized>(&self, key: &Q) -> bool
    where
        K: PartialEq<Q>,
    {
        self.open.is_chosen(key)
    }

    pub fn open(&self) -> &[K] {
        self.open.value()
    }

    pub fn on(&mut self, key: &K, input: Input) -> Vec<Effect<K>> {
        match (input, self.is_open(key)) {
            (Input::Toggle, _) | (Input::Open, false) | (Input::Close, true) => {}
            (Input::Open, true) | (Input::Close, false) => return Vec::new(),
        }
        let before = self.open.value().to_vec();
        self.open.on(choice::Input::Press(key.clone()));
        let closed = before
            .iter()
            .filter(|k| !self.open.is_chosen(*k))
            .cloned()
            .map(Effect::Closed);
        let opened = self
            .open
            .value()
            .iter()
            .filter(|k| !before.contains(k))
            .cloned()
            .map(Effect::Opened);
        closed.chain(opened).collect()
    }
}

#[cfg(test)]
mod tests;
