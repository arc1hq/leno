// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Axis, KeyEvent, Nav, Orientation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub axis: Axis,
    pub looping: bool,
    pub remember: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            axis: Axis::One(Orientation::Vertical),
            looping: false,
            remember: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item<K, E = usize, P = ()> {
    pub key: K,
    pub element: E,
    pub props: P,
    pub disabled: bool,
    pub focusable: bool,
    pub preferred: bool,
}

impl<K, E> Item<K, E> {
    pub fn new(key: K, element: E) -> Self {
        Self {
            key,
            element,
            props: (),
            disabled: false,
            focusable: true,
            preferred: false,
        }
    }
}

impl<K, E, P> Item<K, E, P> {
    pub fn with_props<T>(self, props: T) -> Item<K, E, T> {
        Item {
            key: self.key,
            element: self.element,
            props,
            disabled: self.disabled,
            focusable: self.focusable,
            preferred: self.preferred,
        }
    }
}

fn choose<'a, K: PartialEq, E, P>(
    items: &'a [Item<K, E, P>],
    held: Option<&K>,
    preferred: impl Fn(&Item<K, E, P>) -> bool,
) -> Option<&'a K> {
    items
        .iter()
        .filter(|item| item.focusable)
        .min_by_key(|item| {
            if Some(&item.key) == held {
                0
            } else if item.disabled {
                3
            } else if preferred(item) {
                1
            } else {
                2
            }
        })
        .map(|item| &item.key)
}

pub fn roving_stop<'a, K: PartialEq, E, P>(
    items: &'a [Item<K, E, P>],
    remembered: Option<&K>,
) -> Option<&'a K> {
    choose(items, remembered, |item| item.preferred)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K, E = usize> {
    Focus(E),
    Reveal(K),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move<K, E = usize> {
    pub from: K,
    pub key: K,
    pub shift: bool,
    pub effect: Option<Effect<K, E>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update<K, E = usize> {
    pub effect: Option<Effect<K, E>>,
    pub items_changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Pending<K, E> {
    key: K,
    from: Option<E>,
    before: Option<K>,
    late: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RovingFocus<K, E = usize, P = ()> {
    pub options: Options,
    bound: Vec<Item<K, E, P>>,
    claimed: Option<K>,
    stop: Option<K>,
    remembered: Option<K>,
    holder: Option<E>,
    waiting: Option<Pending<K, E>>,
    replacement: Option<(K, E)>,
    changed: bool,
}

impl<K, E, P> Default for RovingFocus<K, E, P> {
    fn default() -> Self {
        Self {
            options: Options::default(),
            bound: Vec::new(),
            claimed: None,
            stop: None,
            remembered: None,
            holder: None,
            waiting: None,
            replacement: None,
            changed: false,
        }
    }
}

impl<K: Clone + PartialEq, E: Clone + PartialEq, P> RovingFocus<K, E, P> {
    pub fn new(options: Options) -> Self {
        Self {
            options,
            ..Self::default()
        }
    }

    pub fn stop(&self) -> Option<&K> {
        self.stop.as_ref()
    }

    pub fn pending(&self) -> Option<&K> {
        self.replacement
            .as_ref()
            .map(|(key, _)| key)
            .or_else(|| self.waiting.as_ref().map(|wait| &wait.key))
    }

    pub fn needs_task(&self) -> bool {
        self.replacement.is_some() || self.waiting.as_ref().is_some_and(|wait| !wait.late)
    }

    pub fn items(&self) -> impl DoubleEndedIterator<Item = &Item<K, E, P>> {
        self.bound.iter().filter(|item| item.focusable)
    }

    pub fn tab_index(&mut self, item: &Item<K, E, P>) -> i8 {
        self.claim(&item.key, !item.disabled && item.focusable)
    }

    pub fn claim(&mut self, key: &K, eligible: bool) -> i8 {
        if self.stop.is_none() && self.claimed.is_none() && eligible {
            self.claimed = Some(key.clone());
        }
        if self.stop().or(self.claimed.as_ref()) == Some(key) {
            0
        } else {
            -1
        }
    }

    pub fn bind(&mut self, item: Item<K, E, P>) {
        self.bind_at(self.bound.len(), item);
    }

    pub fn bind_at(&mut self, index: usize, item: Item<K, E, P>) {
        if let Some((key, element)) = &mut self.replacement
            && *element == item.element
        {
            if self.remembered.as_ref() == Some(key) {
                self.remembered = Some(item.key.clone());
            }
            if self.stop.as_ref() == Some(key) {
                self.stop = Some(item.key.clone());
            }
            key.clone_from(&item.key);
        }
        self.bound.retain(|other| other.element != item.element);
        self.bound.insert(index.min(self.bound.len()), item);
        self.changed = true;
    }

    pub fn item_mut(&mut self, element: &E) -> Option<&mut Item<K, E, P>> {
        self.bound.iter_mut().find(|item| item.element == *element)
    }

    pub fn reorder(&mut self, mut position: impl FnMut(&E) -> usize) {
        self.bound.sort_by_key(|item| position(&item.element));
    }

    pub fn unbind(&mut self, element: &E, active: Option<&E>) {
        let Some(index) = self.bound.iter().position(|item| item.element == *element) else {
            return;
        };
        let item = self.bound.remove(index);
        self.changed = true;
        let held = self.holder.as_ref() == Some(element);
        if held {
            self.holder = None;
        }
        if (active == Some(element) || (active.is_none() && held))
            && !self.needs_task()
            && self.stop() == Some(&item.key)
        {
            self.replacement = Some((item.key, item.element));
        }
    }

    fn held(&self) -> Option<&K> {
        if self.options.remember {
            self.remembered.as_ref()
        } else {
            self.bound
                .iter()
                .find(|item| Some(&item.element) == self.holder.as_ref())
                .map(|item| &item.key)
        }
    }

    fn undecided(&self) -> bool {
        self.bound.is_empty()
            || (self.needs_task() && !self.items().any(|item| Some(&item.key) == self.pending()))
    }

    pub fn stop_for(&self, preferred: impl Fn(&Item<K, E, P>) -> bool) -> Option<&K> {
        if self.undecided() || !self.bound.iter().any(&preferred) {
            return None;
        }
        choose(&self.bound, self.held(), preferred)
    }

    pub fn stop_of(&self, element: &E) -> Option<&E> {
        if !self.bound.iter().any(|item| item.element == *element) {
            return None;
        }
        let stop = if self.undecided() {
            self.stop()
        } else {
            roving_stop(&self.bound, self.held())
        };
        self.bound
            .iter()
            .find(|item| Some(&item.key) == stop)
            .map(|item| &item.element)
    }

    pub fn check(&mut self) {
        if !self.undecided() {
            self.claimed = None;
            self.stop = roving_stop(&self.bound, self.held()).cloned();
        }
    }

    pub fn reset(&mut self) {
        self.waiting = None;
        self.replacement = None;
        self.remembered = None;
        self.stop = None;
        self.claimed = None;
    }

    pub fn remember(&mut self, key: K) {
        if self.options.remember {
            self.remembered = Some(key.clone());
            self.stop = Some(key);
        }
    }

    pub fn focused(&mut self, element: &E) {
        self.cancel();
        let key = self
            .bound
            .iter()
            .find(|item| item.element == *element)
            .map(|item| item.key.clone());
        self.holder = key.as_ref().map(|_| element.clone());
        if let Some(key) = key {
            self.remember(key);
        }
        if !self.options.remember {
            self.check();
        }
    }

    pub fn blurred(&mut self, element: &E) {
        if self.holder.as_ref() == Some(element) {
            self.holder = None;
            if !self.options.remember {
                self.check();
            }
        }
    }

    pub fn blur_settled(&mut self, element: &E, connected: bool, active: Option<&E>) {
        if connected
            && active != Some(element)
            && self
                .waiting
                .as_ref()
                .is_some_and(|wait| wait.late && wait.from.as_ref() == Some(element))
        {
            self.cancel();
        }
    }

    pub fn cancel(&mut self) {
        let replacement = self.replacement.take();
        let waiting = self.waiting.take();
        if replacement.is_none() && waiting.is_none() {
            return;
        }
        if let Some(wait) = waiting
            && self.remembered.as_ref() == Some(&wait.key)
        {
            self.remembered = wait.before;
        }
        self.check();
    }

    pub fn destroy(&mut self) {
        *self = Self::new(self.options);
    }

    fn wait_for(&mut self, key: K, active: Option<&E>) -> Effect<K, E> {
        self.waiting = Some(Pending {
            key: key.clone(),
            from: active.cloned(),
            before: self.remembered.clone(),
            late: false,
        });
        self.remember(key.clone());
        self.stop = Some(key.clone());
        Effect::Reveal(key)
    }

    pub fn focus_failed(&mut self, element: &E, active: Option<&E>) -> Option<Effect<K, E>> {
        if self.pending().is_some() {
            return None;
        }
        let item = self.bound.iter().find(|item| item.element == *element)?;
        Some(self.wait_for(item.key.clone(), active))
    }

    pub fn focus(&mut self, key: Option<K>, active: Option<&E>) -> Option<Effect<K, E>> {
        self.cancel();
        if let Some(key) = key {
            if let Some(item) = self.items().find(|item| item.key == key) {
                return Some(Effect::Focus(item.element.clone()));
            }
            return Some(self.wait_for(key, active));
        }
        self.items()
            .find(|item| Some(&item.key) == self.stop())
            .or_else(|| self.items().next())
            .map(|item| Effect::Focus(item.element.clone()))
    }

    fn follow(&mut self, active: Option<&E>) -> Option<Effect<K, E>> {
        let key = self.pending()?;
        let from = self
            .replacement
            .as_ref()
            .map(|(_, el)| el)
            .or_else(|| self.waiting.as_ref().and_then(|wait| wait.from.as_ref()));
        if active.is_some() && active != from {
            self.cancel();
            return None;
        }
        let target = self.items().find(|item| item.key == *key)?.element.clone();
        if active == Some(&target) {
            self.focused(&target);
            return None;
        }
        Some(Effect::Focus(target))
    }

    pub fn after_bind(&mut self, active: Option<&E>) -> Update<K, E> {
        self.check();
        Update {
            effect: self.follow(active),
            items_changed: std::mem::take(&mut self.changed),
        }
    }

    pub fn next_task(&mut self, active: Option<&E>) -> Option<Effect<K, E>> {
        if !self.needs_task() {
            return None;
        }
        self.replacement = None;
        if let Some(wait) = &mut self.waiting
            && !wait.late
        {
            wait.late = true;
            if self.remembered.as_ref() == Some(&wait.key) {
                self.remembered.clone_from(&wait.before);
            }
        }
        self.check();
        self.follow(active)
    }

    fn navigate(&mut self, from: K, key: K, element: &E, shift: bool) -> Move<K, E> {
        let effect = if key == from {
            None
        } else {
            self.focus(Some(key.clone()), Some(element))
        };
        Move {
            from,
            key,
            shift,
            effect,
        }
    }

    pub fn keydown(&mut self, event: KeyEvent, element: &E) -> Option<Move<K, E>> {
        self.cancel();
        let nav = event.nav(self.options.axis)?;
        let index = self
            .bound
            .iter()
            .position(|item| item.focusable && item.element == *element)?;
        let from = &self.bound[index];
        let first = || self.items().next();
        let last = || self.items().next_back();
        let next = match nav {
            Nav::First => first(),
            Nav::Last => last(),
            Nav::Next => self.bound[index + 1..]
                .iter()
                .find(|item| item.focusable)
                .or_else(|| if self.options.looping { first() } else { None }),
            Nav::Previous => self.bound[..index]
                .iter()
                .rev()
                .find(|item| item.focusable)
                .or_else(|| if self.options.looping { last() } else { None }),
            Nav::PageUp | Nav::PageDown | Nav::NextGroup | Nav::PreviousGroup => return None,
        }
        .unwrap_or(from);
        Some(self.navigate(
            from.key.clone(),
            next.key.clone(),
            element,
            event.modifiers.shift,
        ))
    }

    pub fn keydown_with(
        &mut self,
        event: KeyEvent,
        element: &E,
        custom: impl FnOnce(KeyEvent, &Item<K, E, P>, &[&Item<K, E, P>]) -> Option<K>,
    ) -> Option<Move<K, E>> {
        self.cancel();
        if event.ignored() {
            return None;
        }
        let items: Vec<_> = self.items().collect();
        let from = items
            .iter()
            .copied()
            .find(|item| item.element == *element)?;
        let key = custom(event, from, &items)?;
        Some(self.navigate(from.key.clone(), key, element, event.modifiers.shift))
    }
}
