// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/layer.md")]

use crate::behavior::popup::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Transient,
    Kept,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer<K> {
    pub key: K,
    pub parent: Option<K>,
    pub kind: Kind,
    pub modal: bool,
    pub peek: bool,
}

impl<K> Layer<K> {
    pub fn transient(key: K) -> Layer<K> {
        Layer {
            key,
            parent: None,
            kind: Kind::Transient,
            modal: false,
            peek: false,
        }
    }

    pub fn kept(key: K) -> Layer<K> {
        Layer {
            key,
            parent: None,
            kind: Kind::Kept,
            modal: false,
            peek: false,
        }
    }

    #[must_use]
    pub fn inside(mut self, parent: K) -> Self {
        self.parent = Some(parent);
        self
    }

    #[must_use]
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    #[must_use]
    pub fn peek(mut self) -> Self {
        self.peek = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed<K> {
    In(K),
    Trigger(K),
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<K> {
    Open(Layer<K>),
    Close(K),
    Root(bool),
    Escape { deaf: Vec<K> },
    Outside { heard: K, landed: Landed<K> },
    Blur,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K> {
    Dismiss(K, Reason),
    Root,
    Pass,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layers<K> {
    open: Vec<Layer<K>>,
    root: bool,
}

impl<K> Default for Layers<K> {
    fn default() -> Layers<K> {
        Layers {
            open: Vec::new(),
            root: false,
        }
    }
}

impl<K: Clone + PartialEq> Layers<K> {
    pub fn top(&self) -> Option<&K> {
        self.open.last().map(|layer| &layer.key)
    }

    pub fn is_open(&self, key: &K) -> bool {
        self.find(key).is_some()
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.open.iter().map(|layer| &layer.key)
    }

    pub fn layers(&self) -> impl DoubleEndedIterator<Item = &Layer<K>> {
        self.open.iter()
    }

    pub fn on(&mut self, input: Input<K>) -> Vec<Effect<K>> {
        match input {
            Input::Open(layer) => {
                self.opened(layer);
                Vec::new()
            }
            Input::Close(key) => {
                self.closed(&key);
                Vec::new()
            }
            Input::Root(root) => {
                self.root = root;
                Vec::new()
            }
            Input::Escape { deaf } => vec![self.escape(&deaf)],
            Input::Outside { heard, landed } => self.outside(&heard, &landed),
            Input::Blur => self.blur(),
        }
    }

    fn find(&self, key: &K) -> Option<usize> {
        self.open.iter().position(|layer| &layer.key == key)
    }

    fn opened(&mut self, layer: Layer<K>) {
        if let Some(at) = self.find(&layer.key) {
            self.open[at] = layer;
            return;
        }
        let child = self
            .open
            .iter()
            .position(|open| open.parent.as_ref() == Some(&layer.key));
        match child {
            Some(at) => self.open.insert(at, layer),
            None => self.open.push(layer),
        }
    }

    fn closed(&mut self, key: &K) {
        let Some(at) = self.find(key) else {
            return;
        };
        let gone = self.open.remove(at);
        for layer in &mut self.open {
            if layer.parent.as_ref() == Some(key) {
                layer.parent.clone_from(&gone.parent);
            }
        }
    }

    fn escape(&self, deaf: &[K]) -> Effect<K> {
        let mut keys = self.open.iter().rev().map(|layer| &layer.key);
        let heard = keys.find(|key| !deaf.contains(key));
        match (heard, self.root) {
            (Some(top), _) => Effect::Dismiss(top.clone(), Reason::EscapeKey),
            (None, true) => Effect::Root,
            (None, false) => Effect::Pass,
        }
    }

    fn outside(&self, heard: &K, landed: &Landed<K>) -> Vec<Effect<K>> {
        let Some(at) = self.find(heard) else {
            return Vec::new();
        };
        let kept = match self.open[at].kind {
            Kind::Kept => true,
            Kind::Transient => self.holds(heard, landed) || self.modal_over(at),
        };
        if kept {
            return Vec::new();
        }
        vec![Effect::Dismiss(heard.clone(), Reason::OutsidePress)]
    }

    fn holds(&self, heard: &K, landed: &Landed<K>) -> bool {
        match landed {
            Landed::In(key) => self.within(key, heard),
            Landed::Trigger(key) => key == heard || self.within(key, heard),
            Landed::Elsewhere => false,
        }
    }

    fn within(&self, key: &K, ancestor: &K) -> bool {
        let mut at = Some(key);
        let mut hops = 0;
        while let Some(key) = at {
            if key == ancestor {
                return true;
            }
            hops += 1;
            if hops > self.open.len() {
                return false;
            }
            at = self.find(key).and_then(|i| self.open[i].parent.as_ref());
        }
        false
    }

    fn modal_over(&self, at: usize) -> bool {
        let heard = &self.open[at].key;
        self.open[at + 1..]
            .iter()
            .any(|layer| layer.modal && !self.within(&layer.key, heard))
    }

    fn blur(&self) -> Vec<Effect<K>> {
        self.open
            .iter()
            .rev()
            .filter(|layer| layer.kind == Kind::Transient)
            .map(|layer| Effect::Dismiss(layer.key.clone(), Reason::FocusOut))
            .collect()
    }
}

#[cfg(test)]
mod tests;
