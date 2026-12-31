// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/focus-recovery.md")]

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LostFocus<K, E = usize, P = ()> {
    pub key: K,
    pub element: E,
    pub props: P,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Focus<E> {
    pub element: E,
    pub prevent_scroll: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusRecovery<K, E = usize, P = ()> {
    bound: Vec<LostFocus<K, E, P>>,
    holder: Option<E>,
    blurred: Option<E>,
    pending: Vec<LostFocus<K, E, P>>,
}

impl<K, E, P> Default for FocusRecovery<K, E, P> {
    fn default() -> Self {
        Self {
            bound: Vec::new(),
            holder: None,
            blurred: None,
            pending: Vec::new(),
        }
    }
}

impl<K, E: Clone + PartialEq, P> FocusRecovery<K, E, P> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn holder(&self) -> Option<&E> {
        self.holder.as_ref()
    }

    fn bound(&self, element: &E) -> bool {
        self.bound.iter().any(|part| part.element == *element)
    }

    fn innermost<'a>(&self, path: &'a [E]) -> Option<&'a E> {
        path.iter().find(|element| self.bound(element))
    }

    pub fn bind(&mut self, element: E, key: K, props: P, active_path: &[E]) {
        self.bound.retain(|part| part.element != element);
        self.bound.push(LostFocus {
            key,
            element,
            props,
        });
        if let Some(owner) = self.innermost(active_path) {
            self.holder = Some(owner.clone());
        }
    }

    pub fn focus_in(&mut self, target_to_root: &[E]) {
        self.holder = self.innermost(target_to_root).cloned();
        self.blurred = None;
    }

    pub fn focus_out(&mut self, target_to_root: &[E]) {
        self.blurred = self.innermost(target_to_root).cloned();
    }

    pub fn unbind(&mut self, element: &E, active_path: &[E]) {
        let Some(index) = self.bound.iter().position(|part| part.element == *element) else {
            return;
        };
        let was_holder = self.holder() == Some(element);
        let held =
            self.innermost(active_path) == Some(element) || (active_path.is_empty() && was_holder);
        let part = self.bound.swap_remove(index);
        if was_holder {
            self.holder = None;
        }
        if held {
            self.pending.push(part);
        }
    }

    pub fn needs_flush(&self) -> bool {
        self.blurred.is_some() || !self.pending.is_empty()
    }

    pub fn flush(
        &mut self,
        active_path: &[E],
        connected: impl Fn(&E) -> bool,
        mut fallback: impl FnMut(&LostFocus<K, E, P>) -> Option<E>,
    ) -> Option<Focus<E>> {
        if let Some(blurred) = self.blurred.take()
            && self.holder() == Some(&blurred)
            && connected(&blurred)
            && !active_path.contains(&blurred)
        {
            self.holder = None;
        }
        for lost in std::mem::take(&mut self.pending) {
            let inside = active_path.contains(&lost.element);
            if (inside && self.bound(&lost.element))
                || (!inside && active_path.first().is_some_and(&connected))
            {
                continue;
            }
            if let Some(element) = fallback(&lost).filter(&connected) {
                return Some(Focus {
                    element,
                    prevent_scroll: true,
                });
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Active {
    Page,
    Detached,
    Disabled,
    Inert,
    Hidden,
    Ancestor,
    Target,
    Elsewhere,
}

pub fn focus_lost(active: Active) -> bool {
    matches!(
        active,
        Active::Page | Active::Detached | Active::Disabled | Active::Inert | Active::Hidden
    )
}

pub fn keep_focus<E>(target: Option<E>, active: Active) -> Option<Focus<E>> {
    target
        .filter(|_| focus_lost(active) || active == Active::Ancestor)
        .map(|element| Focus {
            element,
            prevent_scroll: false,
        })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeepFocus {
    #[default]
    Microtask,
    NextTask,
    Done,
}

impl KeepFocus {
    pub fn restore<E>(&mut self, target: Option<E>, active: Active) -> Option<Focus<E>> {
        *self = match self {
            Self::Microtask => Self::NextTask,
            Self::NextTask => Self::Done,
            Self::Done => return None,
        };
        keep_focus(target, active)
    }
}
