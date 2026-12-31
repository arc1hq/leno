// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
mod stack;

pub use self::stack::{Layout, Pose, Stack};
pub use crate::behavior::swipe::Direction;

use crate::Ms;
use crate::behavior::auto_close::{self, AutoClose, Hold};
use crate::behavior::presence::{self, Presence, Timing};

pub const LIMIT: usize = 3;
pub const TIMEOUT: Ms = Ms(5000);
pub const SWIPE: [Direction; 2] = [Direction::Down, Direction::Right];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    #[default]
    Low,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Timeout,
    ClosePress,
    Swipe(Direction),
    Escape,
    Imperative,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Focus {
    Toast(String),
    Return,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    WakeAt(Ms),
    Announce { id: String, priority: Priority },
    Focus(Focus),
    Closed { id: String, reason: Reason },
    Removed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Add<D> {
    pub id: Option<String>,
    pub data: D,
    pub loading: bool,
    pub priority: Priority,
    pub timeout: Option<Ms>,
}

impl<D> Add<D> {
    pub fn new(data: D) -> Add<D> {
        Add {
            id: None,
            data,
            loading: false,
            priority: Priority::Low,
            timeout: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update<D> {
    pub data: Option<D>,
    pub loading: Option<bool>,
    pub priority: Option<Priority>,
    pub timeout: Option<Option<Ms>>,
}

impl<D> Default for Update<D> {
    fn default() -> Update<D> {
        Update {
            data: None,
            loading: None,
            priority: None,
            timeout: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<D> {
    Update(String, Update<D>),
    Settle {
        id: String,
        data: D,
        timeout: Option<Ms>,
        priority: Priority,
    },
    Close(String, Reason),
    CloseAll(Reason),
    Hover(bool),
    FocusIn(String),
    FocusOut(String),
    Window(bool),
    Jump,
    Wake,
}

#[derive(Clone, Debug, PartialEq)]
struct Entry<D> {
    id: String,
    data: D,
    loading: bool,
    priority: Priority,
    timeout: Option<Ms>,
    presence: Presence,
    close: AutoClose,
    left: Option<Reason>,
    limited: bool,
}

impl<D> Entry<D> {
    fn live(&self) -> bool {
        self.presence.shown()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown<'a, D> {
    pub id: &'a str,
    pub data: &'a D,
    pub index: usize,
    pub limited: bool,
    pub closing: bool,
    pub left_by: Option<Direction>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toasts<D> {
    list: Vec<Entry<D>>,
    exit: Ms,
    issued: u64,
    hovering: bool,
    focus: Option<String>,
    window_active: bool,
    leave_held: bool,
}

impl<D> Default for Toasts<D> {
    fn default() -> Toasts<D> {
        Toasts {
            list: Vec::new(),
            exit: Ms::ZERO,
            issued: 0,
            hovering: false,
            focus: None,
            window_active: true,
            leave_held: false,
        }
    }
}

impl<D> Toasts<D> {
    pub fn new() -> Toasts<D> {
        Toasts::default()
    }

    #[must_use]
    pub fn exit(mut self, exit: Ms) -> Self {
        self.exit = exit;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn expanded(&self) -> bool {
        self.hovering || self.focus.is_some()
    }

    pub fn focused(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    pub fn front(&self) -> Option<&str> {
        self.list
            .iter()
            .find(|e| e.live() && !e.limited)
            .map(|e| e.id.as_str())
    }

    pub fn get(&self, id: &str) -> Option<&D> {
        self.list.iter().find(|e| e.id == id).map(|e| &e.data)
    }

    pub fn is_live(&self, id: &str) -> bool {
        self.list.iter().any(|e| e.id == id && e.live())
    }

    pub fn shown(&self) -> Vec<Shown<'_, D>> {
        let mut index = 0;
        self.list
            .iter()
            .map(|e| {
                let closing = !e.live();
                let left_by = match e.left {
                    Some(Reason::Swipe(direction)) => Some(direction),
                    Some(
                        Reason::Timeout | Reason::ClosePress | Reason::Escape | Reason::Imperative,
                    )
                    | None => None,
                };
                let shown = Shown {
                    id: &e.id,
                    data: &e.data,
                    index,
                    limited: e.limited,
                    closing,
                    left_by,
                };
                if !closing {
                    index += 1;
                }
                shown
            })
            .collect()
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.list
            .iter()
            .flat_map(|e| e.presence.wake_at().into_iter().chain(e.close.wake_at()))
            .min()
    }

    fn full(e: &Entry<D>) -> Option<Ms> {
        let full = e.timeout.unwrap_or(TIMEOUT);
        (!e.loading && full > Ms::ZERO).then_some(full)
    }

    fn restart(&mut self, at: usize, now: Ms) {
        let input = match Self::full(&self.list[at]) {
            Some(after) => auto_close::Input::Start { after },
            None => auto_close::Input::Stop,
        };
        self.list[at].close.on(input, now);
    }

    fn relimit(&mut self) {
        let mut seen = 0;
        for e in &mut self.list {
            if e.live() {
                e.limited = seen >= LIMIT;
                seen += 1;
            } else {
                e.limited = false;
            }
        }
    }

    fn hold(&mut self, now: Ms) {
        let holds = [
            (Hold::Hover, self.hovering),
            (Hold::Focus, self.focus.is_some()),
            (Hold::Window, !self.window_active),
        ];
        for e in &mut self.list {
            for (hold, on) in holds {
                e.close.on(auto_close::Input::Hold(hold, on), now);
            }
        }
    }

    fn wake(&self, mut effects: Vec<Effect>) -> Vec<Effect> {
        if let Some(due) = self.wake_at() {
            effects.push(Effect::WakeAt(due));
        }
        effects
    }

    pub fn add(&mut self, mut new: Add<D>, now: Ms) -> (String, Vec<Effect>) {
        let id = new.id.take().unwrap_or_else(|| {
            self.issued += 1;
            format!("#{}", self.issued)
        });
        let mut effects = Vec::new();
        let at = self.list.iter().position(|e| e.id == id);
        let at = match at.map(|at| (at, self.list[at].live())) {
            Some((at, true)) => {
                let e = &mut self.list[at];
                e.data = new.data;
                e.loading = new.loading;
                e.priority = new.priority;
                e.timeout = new.timeout;
                at
            }
            Some((at, false)) => {
                self.list.remove(at);
                effects.push(Effect::Removed(id.clone()));
                self.insert(&id, new, now);
                0
            }
            None => {
                self.insert(&id, new, now);
                0
            }
        };
        self.relimit();
        self.restart(at, now);
        self.hold(now);
        effects.push(Effect::Announce {
            id: id.clone(),
            priority: self.list[at].priority,
        });
        (id, self.wake(effects))
    }

    fn insert(&mut self, id: &str, new: Add<D>, now: Ms) {
        let mut presence = Presence::new(Timing {
            exit: self.exit,
            ..Timing::default()
        });
        presence.on(presence::Input::Show, now);
        self.list.insert(
            0,
            Entry {
                id: id.to_owned(),
                data: new.data,
                loading: new.loading,
                priority: new.priority,
                timeout: new.timeout,
                presence,
                close: AutoClose::new(),
                left: None,
                limited: false,
            },
        );
    }

    pub fn on(&mut self, input: Input<D>, now: Ms) -> Vec<Effect> {
        let mut effects = Vec::new();
        match input {
            Input::Update(id, update) => self.update(&id, update, now, &mut effects),
            Input::Settle {
                id,
                data,
                timeout,
                priority,
            } => {
                if let Some(at) = self.list.iter().position(|e| e.id == id && e.live()) {
                    let e = &mut self.list[at];
                    e.data = data;
                    e.loading = false;
                    e.timeout = timeout;
                    e.priority = priority;
                    self.restart(at, now);
                    effects.push(Effect::Announce { id, priority });
                }
            }
            Input::Close(id, reason) => {
                if let Some(at) = self.list.iter().position(|e| e.id == id && e.live()) {
                    self.close(&[at], reason, now, &mut effects);
                }
            }
            Input::CloseAll(reason) => {
                let live: Vec<usize> = (0..self.list.len())
                    .filter(|&at| self.list[at].live())
                    .collect();
                self.close(&live, reason, now, &mut effects);
            }
            Input::Hover(true) => {
                self.leave_held = false;
                self.hovering = !self.list.is_empty();
            }
            Input::Hover(false) => {
                if self.list.iter().any(|e| !e.live()) {
                    self.leave_held = self.hovering;
                } else {
                    self.hovering = false;
                }
            }
            Input::FocusIn(id) => {
                if self.is_live(&id) {
                    self.focus = Some(id);
                }
            }
            Input::FocusOut(id) => {
                if self.focus.as_deref() == Some(id.as_str()) {
                    self.focus = None;
                }
            }
            Input::Window(active) => self.window_active = active,
            Input::Jump => {
                if let Some(front) = self.front().map(str::to_owned) {
                    self.focus = Some(front.clone());
                    effects.push(Effect::Focus(Focus::Toast(front)));
                }
            }
            Input::Wake => self.expire(now, &mut effects),
        }
        self.hold(now);
        self.wake(effects)
    }

    fn update(&mut self, id: &str, update: Update<D>, now: Ms, effects: &mut Vec<Effect>) {
        let Some(at) = self.list.iter().position(|e| e.id == id && e.live()) else {
            return;
        };
        let e = &mut self.list[at];
        let was_loading = e.loading;
        let spoken = update.data.is_some();
        if let Some(data) = update.data {
            e.data = data;
        }
        if let Some(priority) = update.priority {
            e.priority = priority;
        }
        if let Some(loading) = update.loading {
            e.loading = loading;
        }
        let named = update.timeout.is_some();
        if let Some(timeout) = update.timeout {
            e.timeout = timeout;
        }
        let priority = e.priority;
        let left_loading = was_loading && !e.loading;
        let stops = e.loading || e.timeout == Some(Ms::ZERO);
        if stops {
            e.close.on(auto_close::Input::Stop, now);
        } else if named || left_loading {
            self.restart(at, now);
        }
        if spoken {
            effects.push(Effect::Announce {
                id: id.to_owned(),
                priority,
            });
        }
    }

    fn close(&mut self, at: &[usize], reason: Reason, now: Ms, effects: &mut Vec<Effect>) {
        if at.is_empty() {
            return;
        }
        let held = self
            .focus
            .as_deref()
            .and_then(|f| at.iter().copied().find(|&i| self.list[i].id == f));
        for &i in at {
            let e = &mut self.list[i];
            e.presence.on(presence::Input::Hide, now);
            e.close.on(auto_close::Input::Stop, now);
            e.left = Some(reason);
            effects.push(Effect::Closed {
                id: e.id.clone(),
                reason,
            });
        }
        self.relimit();
        if let Some(i) = held {
            let target = self.successor(i);
            self.focus.clone_from(&target);
            effects.push(Effect::Focus(target.map_or(Focus::Return, Focus::Toast)));
        }
        if !self.list.iter().any(Entry::live) {
            self.hovering = false;
            self.focus = None;
            self.leave_held = false;
        }
        self.drop_gone(effects);
    }

    fn drop_gone(&mut self, effects: &mut Vec<Effect>) {
        let gone: Vec<String> = self
            .list
            .iter()
            .filter(|e| !e.presence.mounted())
            .map(|e| e.id.clone())
            .collect();
        self.list.retain(|e| e.presence.mounted());
        effects.extend(gone.into_iter().map(Effect::Removed));
    }

    fn successor(&self, at: usize) -> Option<String> {
        let open = |e: &&Entry<D>| e.live() && !e.limited;
        self.list[at + 1..]
            .iter()
            .find(open)
            .or_else(|| self.list[..at].iter().rev().find(open))
            .map(|e| e.id.clone())
    }

    fn expire(&mut self, now: Ms, effects: &mut Vec<Effect>) {
        let mut due = Vec::new();
        for e in &mut self.list {
            e.presence.on(presence::Input::Wake, now);
            if !e.close.on(auto_close::Input::Wake, now).is_empty() {
                due.push(e.id.clone());
            }
        }
        self.drop_gone(effects);
        if self.leave_held && self.list.iter().all(Entry::live) {
            self.leave_held = false;
            self.hovering = false;
        }
        let due: Vec<usize> = due
            .iter()
            .filter_map(|id| self.list.iter().position(|e| e.id == *id))
            .collect();
        self.close(&due, Reason::Timeout, now, effects);
    }
}

#[cfg(test)]
mod tests;
