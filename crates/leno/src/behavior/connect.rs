// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/connect.md")]

#[cfg(test)]
mod tests;

use crate::{
    Point, Rect,
    behavior::spatial::{Direction, nearest_in_direction},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    Keyboard,
    Pointer { id: u64, at: Point },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Source,
    Target,
    Candidate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Drag,
    ConnectKey,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft<K> {
    pub from: K,
    pub to: Option<K>,
    pub screen: Point,
    pub pointer: Option<u64>,
}

impl<K> Draft<K> {
    pub fn point(&self, map: impl FnOnce(Point) -> Point) -> Point {
        map(self.screen)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<K> {
    Target(Option<K>),
    Arrow(Direction),
    Enter,
    Space,
    Escape,
    Tab,
    Move { id: u64, at: Point },
    Up(u64),
    Cancel(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<K> {
    Pass,
    Handled,
    Rejected,
    Start(K),
    Target(K),
    Commit { from: K, to: K, reason: Reason },
    Cancel { from: K, announce: bool },
}

#[derive(Clone, Debug, PartialEq)]
struct Session<K> {
    draft: Draft<K>,
    source: Rect,
    targets: Vec<(K, Rect)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Connect<K> {
    radius: f32,
    session: Option<Session<K>>,
}

impl<K> Default for Connect<K> {
    fn default() -> Self {
        Self {
            radius: 28.0,
            session: None,
        }
    }
}

fn center([x, y, w, h]: Rect) -> Point {
    [x + w / 2.0, y + h / 2.0]
}

fn available<K: Clone + PartialEq>(
    from: &K,
    ports: &[(K, Rect)],
    can_connect: impl Fn(&K, &K) -> bool,
) -> Vec<(K, Rect)> {
    ports
        .iter()
        .filter(|(key, _)| key != from && can_connect(from, key))
        .cloned()
        .collect()
}

impl<K: Clone + PartialEq> Connect<K> {
    #[must_use]
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    pub fn active(&self) -> bool {
        self.session.is_some()
    }

    pub fn draft(&self) -> Option<&Draft<K>> {
        Some(&self.session.as_ref()?.draft)
    }

    pub fn role(&self, key: &K) -> Option<Role> {
        let session = self.session.as_ref()?;
        if key == &session.draft.from {
            return Some(Role::Source);
        }
        if Some(key) == session.draft.to.as_ref() {
            return Some(Role::Target);
        }
        session.rect(key).map(|_| Role::Candidate)
    }

    pub fn start(
        &mut self,
        from: K,
        start: Start,
        ports: &[(K, Rect)],
        can_connect: impl Fn(&K, &K) -> bool,
    ) -> Effect<K> {
        if self.active() {
            return Effect::Pass;
        }
        let Some(&(_, source)) = ports.iter().find(|(key, _)| *key == from) else {
            return Effect::Pass;
        };
        let targets = available(&from, ports, can_connect);
        let (screen, pointer, effect) = match start {
            Start::Keyboard if targets.is_empty() => return Effect::Pass,
            Start::Keyboard => (center(source), None, Effect::Start(from.clone())),
            Start::Pointer { id, at } => (at, Some(id), Effect::Handled),
        };
        self.session = Some(Session {
            draft: Draft {
                from,
                to: None,
                screen,
                pointer,
            },
            source,
            targets,
        });
        effect
    }

    pub fn refresh(
        &mut self,
        ports: &[(K, Rect)],
        can_connect: impl Fn(&K, &K) -> bool,
    ) -> Effect<K> {
        let Some(session) = self.session.as_mut() else {
            return Effect::Pass;
        };
        let from = &session.draft.from;
        let Some(&(_, source)) = ports.iter().find(|(key, _)| key == from) else {
            return self.cancel();
        };
        session.source = source;
        session.targets = available(from, ports, can_connect);
        if session.targets.is_empty() && session.draft.pointer.is_none() {
            return self.cancel();
        }
        if let Some(rect) = session.draft.to.as_ref().and_then(|key| session.rect(key)) {
            session.draft.screen = center(rect);
        } else {
            session.draft.to = None;
            if session.draft.pointer.is_none() {
                session.draft.screen = center(source);
            }
        }
        Effect::Handled
    }

    pub fn cancel(&mut self) -> Effect<K> {
        let Some(Session { draft, .. }) = self.session.take() else {
            return Effect::Pass;
        };
        Effect::Cancel {
            from: draft.from,
            announce: draft.pointer.is_none(),
        }
    }

    pub fn commit(&mut self, reason: Reason) -> Effect<K> {
        let Some(Session { draft, .. }) = self.session.take() else {
            return Effect::Pass;
        };
        match draft.to {
            Some(to) => Effect::Commit {
                from: draft.from,
                to,
                reason,
            },
            None => Effect::Cancel {
                from: draft.from,
                announce: false,
            },
        }
    }

    pub fn on_if(
        &mut self,
        input: Input<K>,
        accept: impl FnOnce(&K, &K, Reason) -> bool,
    ) -> Effect<K> {
        let effect = self.on(input);
        if let Effect::Commit { from, to, reason } = &effect
            && !accept(from, to, *reason)
        {
            return Effect::Rejected;
        }
        effect
    }

    pub fn on(&mut self, input: Input<K>) -> Effect<K> {
        let Some(session) = self.session.as_mut() else {
            return Effect::Pass;
        };
        match input {
            Input::Target(target) => session.target(target),
            Input::Escape | Input::Tab => self.cancel(),
            Input::Arrow(direction) => session.advance(direction),
            Input::Enter | Input::Space => {
                if session.draft.to.is_some() {
                    self.commit(Reason::ConnectKey)
                } else {
                    Effect::Handled
                }
            }
            Input::Move { id, at } => {
                if session.draft.pointer != Some(id) {
                    return Effect::Pass;
                }
                session.snap(at, self.radius);
                Effect::Handled
            }
            Input::Up(id) | Input::Cancel(id) => {
                if session.draft.pointer != Some(id) {
                    return Effect::Pass;
                }
                if matches!(input, Input::Up(_)) {
                    self.commit(Reason::Drag)
                } else {
                    self.cancel()
                }
            }
        }
    }
}

impl<K: Clone + PartialEq> Session<K> {
    fn rect(&self, key: &K) -> Option<Rect> {
        self.targets.iter().find(|(k, _)| k == key).map(|(_, r)| *r)
    }

    fn target(&mut self, target: Option<K>) -> Effect<K> {
        let Some(key) = target else {
            self.draft.to = None;
            return Effect::Handled;
        };
        let Some(rect) = self.rect(&key) else {
            return Effect::Pass;
        };
        self.draft.to = Some(key.clone());
        self.draft.screen = center(rect);
        Effect::Target(key)
    }

    fn advance(&mut self, direction: Direction) -> Effect<K> {
        let origin = self
            .draft
            .to
            .as_ref()
            .and_then(|k| self.rect(k))
            .unwrap_or(self.source);
        let candidates: Vec<_> = self.targets.iter().map(|(_, r)| *r).collect();
        let Some(at) = nearest_in_direction(origin, &candidates, direction) else {
            return Effect::Handled;
        };
        self.target(Some(self.targets[at].0.clone()))
    }

    fn snap(&mut self, at: Point, radius: f32) {
        let nearest = self
            .targets
            .iter()
            .filter_map(|(key, rect)| {
                let point = center(*rect);
                let distance = (at[0] - point[0]).hypot(at[1] - point[1]);
                (distance <= radius).then_some((distance, key, point))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        self.draft.to = nearest.map(|(_, key, _)| key.clone());
        self.draft.screen = nearest.map_or(at, |(_, _, point)| point);
    }
}
