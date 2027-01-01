// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/stepper.md")]

#[cfg(test)]
mod tests;

/// What the host knows about a step, apart from where the person is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    /// Done once the person is past it.
    #[default]
    Auto,
    /// Done, even ahead of the current step.
    Done,
    /// It needs attention, wherever the person is.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct Step<K> {
    pub key: K,
    pub mark: Mark,
    pub disabled: bool,
}

impl<K> Step<K> {
    pub const fn new(key: K) -> Self {
        Self {
            key,
            mark: Mark::Auto,
            disabled: false,
        }
    }

    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Done,
    Current,
    Upcoming,
    Failed,
}

/// Everything to draw and say about one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub status: Status,
    /// Also true for a current step that failed.
    pub current: bool,
    pub disabled: bool,
    /// The person has to finish an earlier step first.
    pub locked: bool,
}

impl State {
    /// Whether the person can go there now.
    pub const fn reachable(self) -> bool {
        !self.disabled && !self.locked
    }
}

/// A step's state in English, such as “Current step, failed”.
pub const fn state_text(state: State) -> &'static str {
    match (state.status, state.disabled) {
        (Status::Done, false) => "Done",
        (Status::Done, true) => "Done, disabled",
        (Status::Current, _) => "Current step",
        (Status::Failed, _) if state.current => "Current step, failed",
        (Status::Failed, false) => "Failed",
        (Status::Failed, true) => "Failed, disabled",
        (Status::Upcoming, true) => "Disabled",
        (Status::Upcoming, false) if state.locked => "Not available yet",
        (Status::Upcoming, false) => "Not started",
    }
}

/// The steps of a task for one render, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct Stepper<K> {
    steps: Vec<Step<K>>,
    current: usize,
    linear: bool,
}

impl<K: PartialEq> Stepper<K> {
    /// An unknown `current` counts as the first step.
    pub fn new(steps: impl IntoIterator<Item = Step<K>>, current: &K) -> Self {
        let steps: Vec<_> = steps.into_iter().collect();
        let current = steps.iter().position(|step| step.key == *current);
        Self {
            steps,
            current: current.unwrap_or(0),
            linear: true,
        }
    }
}

impl<K> Stepper<K> {
    /// Steps are taken in order unless this is false.
    pub fn linear(mut self, linear: bool) -> Self {
        self.linear = linear;
        self
    }

    pub fn steps(&self) -> &[Step<K>] {
        &self.steps
    }

    /// Where the person is. 0 without steps.
    pub fn current(&self) -> usize {
        self.current
    }

    pub fn state(&self, at: usize) -> Option<State> {
        let step = self.steps.get(at)?;
        let current = at == self.current;
        let status = match step.mark {
            Mark::Failed => Status::Failed,
            Mark::Auto | Mark::Done if current => Status::Current,
            Mark::Done => Status::Done,
            Mark::Auto if at < self.current => Status::Done,
            Mark::Auto => Status::Upcoming,
        };
        Some(State {
            status,
            current,
            disabled: step.disabled,
            locked: self.locked(at),
        })
    }

    /// People can go back to any step, and forward to the next one or past
    /// steps that are done or disabled.
    fn locked(&self, at: usize) -> bool {
        let ahead = self.steps.get(self.current + 1..at).unwrap_or_default();
        let passes = |step: &Step<K>| step.disabled || step.mark == Mark::Done;
        self.linear && !ahead.iter().all(passes)
    }

    /// The step to go to when this one is pressed. None when it is current or
    /// out of reach.
    pub fn press(&self, at: usize) -> Option<&K> {
        let state = self.state(at)?;
        (state.reachable() && !state.current).then_some(&self.steps[at].key)
    }

    /// Where a Next button goes. It skips disabled steps.
    pub fn next(&self) -> Option<&K> {
        let ahead = self.steps.iter().skip(self.current + 1);
        ahead.into_iter().find(|step| !step.disabled).map(key)
    }

    /// Where a Back button goes. It skips disabled steps.
    pub fn previous(&self) -> Option<&K> {
        let behind = self.steps.iter().take(self.current).rev();
        behind.into_iter().find(|step| !step.disabled).map(key)
    }
}

fn key<K>(step: &Step<K>) -> &K {
    &step.key
}
