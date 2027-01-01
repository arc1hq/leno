// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::Ms;

pub const LATE_VALUE_WAIT: Ms = Ms(1000);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Space,
    Enter,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Escape,
    Tab,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub modified: bool,
    pub prevented: bool,
    pub rtl: bool,
}

impl From<Key> for KeyEvent {
    fn from(key: Key) -> Self {
        Self {
            key,
            modified: false,
            prevented: false,
            rtl: false,
        }
    }
}

impl KeyEvent {
    pub(crate) fn logical(self) -> Key {
        match (self.key, self.rtl) {
            (Key::Left, true) => Key::Right,
            (Key::Right, true) => Key::Left,
            (key, _) => key,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Keyboard,
    Programmatic,
    Pointer { focused: bool },
}

impl Source {
    pub fn pointer(self) -> bool {
        matches!(self, Self::Pointer { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Drag,
    MoveKey,
    Imperative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Grab,
    Move,
    Drop,
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Handling {
    #[default]
    Pass,
    Handled,
    Prevent,
    Stop,
    PreventAndStop,
}

impl Handling {
    pub fn handled(self) -> bool {
        self != Self::Pass
    }
    pub fn prevent_default(self) -> bool {
        matches!(self, Self::Prevent | Self::PreventAndStop)
    }
    pub fn stop_propagation(self) -> bool {
        matches!(self, Self::Stop | Self::PreventAndStop)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft<K, V> {
    pub key: K,
    pub keys: Vec<K>,
    pub value: V,
    pub source: Source,
    pub moved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal<K, V, P> {
    pub key: K,
    pub reason: Reason,
    pub value: V,
    pub place: P,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message<K, P> {
    pub phase: Phase,
    pub key: K,
    pub count: usize,
    pub place: P,
}

impl<K, P> Message<K, P> {
    pub(crate) fn format(&self, name: &str, at: &str, preposition: &str) -> String {
        let label = if self.count > 1 {
            format!("{} items", self.count)
        } else {
            name.to_owned()
        };
        match self.phase {
            Phase::Grab => format!("Picked up {label}, {at}."),
            Phase::Move => format!("{label}, {at}."),
            Phase::Drop => format!("Dropped {label} {preposition} {at}."),
            Phase::Cancel => format!("Moved {label} back to {at}."),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome<K, V, P> {
    pub handling: Handling,
    pub message: Option<Message<K, P>>,
    pub proposal: Option<Proposal<K, V, P>>,
    pub refocus: bool,
}

impl<K, V, P> Default for Outcome<K, V, P> {
    fn default() -> Self {
        Self {
            handling: Handling::Pass,
            message: None,
            proposal: None,
            refocus: false,
        }
    }
}

pub trait Layout<K, V> {
    type Place: Clone;
    const STOP_KEYS: bool = false;
    const GROUP: bool = true;
    const FOLLOW_POINTER_FOCUS: bool = false;

    fn pick(&mut self, value: &V, key: &K) -> Option<(Vec<K>, V)>;
    fn rebase(&self, draft: &Draft<K, V>, value: &V) -> Option<(Vec<K>, V)>;
    fn locate(&self, base: &V, draft: &Draft<K, V>, shown: &V) -> Self::Place;
    fn step(&mut self, draft: &Draft<K, V>, event: KeyEvent) -> Option<V>;
}

#[derive(Clone, Debug)]
struct Waiting<V> {
    earlier: Vec<V>,
    value: V,
    due: Ms,
}

#[derive(Clone, Debug)]
pub struct Moves<K, V, M> {
    pub options: M,
    owner: V,
    held: Option<Draft<K, V>>,
    waiting: Option<Waiting<V>>,
}

impl<K: Clone + PartialEq, V: Clone + PartialEq, M: Layout<K, V>> Moves<K, V, M> {
    pub(crate) fn start(owner: V, options: M) -> Self {
        Self {
            owner,
            options,
            held: None,
            waiting: None,
        }
    }

    pub fn draft(&self) -> Option<&Draft<K, V>> {
        self.held.as_ref()
    }

    pub fn latest(&self) -> &V {
        self.waiting.as_ref().map_or(&self.owner, |w| &w.value)
    }

    pub fn shown(&self) -> &V {
        self.held
            .as_ref()
            .map_or_else(|| self.latest(), |d| &d.value)
    }

    pub fn moving(&self, key: &K) -> bool {
        self.held.as_ref().is_some_and(|d| d.keys.contains(key))
    }

    pub fn dragging(&self, key: &K) -> bool {
        self.pointer().is_some() && self.moving(key)
    }

    pub(crate) fn pointer(&self) -> Option<&Draft<K, V>> {
        self.held.as_ref().filter(|d| d.source.pointer())
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.waiting.as_ref().map(|w| w.due)
    }

    pub fn wake(&mut self, now: Ms) {
        if self.wake_at().is_some_and(|due| now >= due) {
            self.waiting = None;
        }
    }

    /// Stop waiting for the app to apply a drop, such as when it answers a
    /// proposal at once. The next owner value shows as it is.
    pub fn settle(&mut self) {
        self.waiting = None;
    }

    pub fn sync(&mut self, value: V, now: Ms) {
        if self.owner == value {
            self.wake(now);
            return;
        }
        self.owner = value;
        if let Some(wait) = &mut self.waiting
            && let Some(at) = wait.earlier.iter().position(|v| *v == self.owner)
        {
            wait.earlier.drain(..=at);
            wait.due = now.after(LATE_VALUE_WAIT);
            return;
        }
        self.waiting = None;
        self.rebase();
    }

    pub fn rebase(&mut self) {
        if let Some(mut draft) = self.held.take()
            && let Some((keys, value)) = self.options.rebase(&draft, self.latest())
        {
            draft.keys = keys;
            draft.value = value;
            self.held = Some(draft);
        }
    }

    fn message(&self, draft: &Draft<K, V>, phase: Phase) -> Message<K, M::Place> {
        let value = if phase == Phase::Cancel {
            self.latest()
        } else {
            &draft.value
        };
        Message {
            phase,
            key: draft.key.clone(),
            count: if M::GROUP { draft.keys.len() } else { 1 },
            place: self.options.locate(self.latest(), draft, value),
        }
    }

    pub fn grab(&mut self, key: &K) -> Outcome<K, V, M::Place> {
        self.pick_up(key, Source::Programmatic)
    }

    pub fn pointer_start(&mut self, key: &K, focused: bool) -> Outcome<K, V, M::Place> {
        self.pick_up(key, Source::Pointer { focused })
    }

    pub fn pick_up(&mut self, key: &K, source: Source) -> Outcome<K, V, M::Place> {
        if self.held.is_some() {
            return Outcome::default();
        }
        let value = self.waiting.as_ref().map_or(&self.owner, |w| &w.value);
        let Some((keys, value)) = self.options.pick(value, key) else {
            return Outcome::default();
        };
        let draft = Draft {
            key: key.clone(),
            keys,
            value,
            source,
            moved: false,
        };
        let message = self.message(&draft, Phase::Grab);
        let refocus = !source.pointer() && message.count > 1;
        self.held = Some(draft);
        Outcome {
            message: Some(message),
            refocus,
            ..Outcome::default()
        }
    }

    pub(crate) fn update(&mut self, value: V) -> Outcome<K, V, M::Place> {
        let Some(mut draft) = self.held.take() else {
            return Outcome::default();
        };
        let mut out = Outcome::default();
        if value != draft.value {
            draft.value = value;
            draft.moved = true;
            out.message = Some(self.message(&draft, Phase::Move));
            out.refocus = !draft.source.pointer();
        }
        self.held = Some(draft);
        out
    }

    pub fn proposal(&self) -> Option<Proposal<K, V, M::Place>> {
        let draft = self.draft()?;
        if draft.value == *self.latest() {
            return None;
        }
        Some(Proposal {
            key: draft.key.clone(),
            reason: if draft.source.pointer() {
                Reason::Drag
            } else {
                Reason::MoveKey
            },
            value: draft.value.clone(),
            place: self.options.locate(self.latest(), draft, &draft.value),
        })
    }

    pub(crate) fn imperative(&self, key: &K, value: V) -> Outcome<K, V, M::Place> {
        if self.latest() == &value {
            return Outcome::default();
        }
        let draft = Draft {
            key: key.clone(),
            keys: vec![key.clone()],
            value,
            source: Source::Programmatic,
            moved: true,
        };
        let message = self.message(&draft, Phase::Drop);
        let proposal = Proposal {
            key: key.clone(),
            reason: Reason::Imperative,
            value: draft.value,
            place: message.place.clone(),
        };
        Outcome {
            message: Some(message),
            proposal: Some(proposal),
            refocus: true,
            ..Outcome::default()
        }
    }

    fn follow(draft: &Draft<K, V>) -> bool {
        !draft.source.pointer()
            || (M::FOLLOW_POINTER_FOCUS && draft.source == Source::Pointer { focused: true })
    }

    pub fn release(&mut self, now: Ms) -> Outcome<K, V, M::Place> {
        self.release_with(now, |_| true)
    }

    pub fn release_with(
        &mut self,
        now: Ms,
        accept: impl FnOnce(&Proposal<K, V, M::Place>) -> bool,
    ) -> Outcome<K, V, M::Place> {
        let proposal = self.proposal();
        if let Some(change) = &proposal
            && !accept(change)
        {
            return self.cancel();
        }
        let Some(draft) = self.held.take() else {
            return Outcome::default();
        };
        let message = self.message(&draft, Phase::Drop);
        let refocus = Self::follow(&draft);
        if proposal.is_some() {
            let mut earlier = Vec::new();
            if let Some(wait) = self.waiting.take() {
                earlier = wait.earlier;
                earlier.push(wait.value);
            }
            self.waiting = Some(Waiting {
                earlier,
                value: draft.value,
                due: now.after(LATE_VALUE_WAIT),
            });
        }
        Outcome {
            message: Some(message),
            proposal,
            refocus,
            ..Outcome::default()
        }
    }

    pub fn cancel(&mut self) -> Outcome<K, V, M::Place> {
        let Some(draft) = self.held.take() else {
            return Outcome::default();
        };
        Outcome {
            message: Some(self.message(&draft, Phase::Cancel)),
            refocus: Self::follow(&draft),
            ..Outcome::default()
        }
    }

    pub fn pointer_end(&mut self, cancelled: bool, now: Ms) -> Outcome<K, V, M::Place> {
        if self.pointer().is_none() {
            return Outcome::default();
        }
        if cancelled {
            self.cancel()
        } else {
            self.release(now)
        }
    }

    pub fn focus_left(&mut self) -> Outcome<K, V, M::Place> {
        if self
            .held
            .as_ref()
            .is_some_and(|d| d.source == Source::Keyboard)
        {
            return Outcome {
                refocus: false,
                ..self.cancel()
            };
        }
        Outcome::default()
    }

    pub fn keydown(
        &mut self,
        item: &K,
        event: impl Into<KeyEvent>,
        now: Ms,
    ) -> Outcome<K, V, M::Place> {
        self.keydown_with(item, event, now, |_| true)
    }

    pub fn keydown_with(
        &mut self,
        item: &K,
        event: impl Into<KeyEvent>,
        now: Ms,
        accept: impl FnOnce(&Proposal<K, V, M::Place>) -> bool,
    ) -> Outcome<K, V, M::Place> {
        let event = event.into();
        let toggle = matches!(event.key, Key::Space | Key::Enter);
        let Some(draft) = &self.held else {
            if event.prevented || event.modified || !toggle {
                return Outcome::default();
            }
            let mut out = self.pick_up(item, Source::Keyboard);
            if out.message.is_some() {
                out.handling = Handling::Prevent;
            }
            return out;
        };
        if event.prevented || draft.source.pointer() {
            return Outcome {
                handling: Handling::Handled,
                ..Outcome::default()
            };
        }
        if event.key == Key::Tab {
            return Outcome {
                handling: Handling::Handled,
                refocus: false,
                ..self.cancel()
            };
        }
        let mut prevent = true;
        let mut out = if toggle {
            self.release_with(now, accept)
        } else if event.key == Key::Escape {
            self.cancel()
        } else if let Some(value) = self.options.step(draft, event) {
            self.update(value)
        } else {
            prevent = false;
            Outcome::default()
        };
        out.handling = match (prevent, M::STOP_KEYS || event.key == Key::Escape) {
            (true, true) => Handling::PreventAndStop,
            (true, false) => Handling::Prevent,
            (false, true) => Handling::Stop,
            (false, false) => Handling::Handled,
        };
        out
    }
}
