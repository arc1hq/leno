// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/presence.md")]

use crate::Ms;
use crate::behavior::auto_close::{self, AutoClose, Hold};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    pub delay: Ms,
    pub at_least: Ms,
    pub grace: Ms,
    pub exit: Ms,
    pub linger: Option<Ms>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Show,
    ShowNow,
    Hide,
    Hold(Hold, bool),
    Wake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Entered,
    Leaving,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Hidden,
    Coming { at: Ms },
    Shown { since: Ms },
    Staying { since: Ms, until: Ms },
    Leaving { until: Ms },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presence {
    timing: Timing,
    phase: Phase,
    linger: AutoClose,
}

impl Presence {
    pub fn new(timing: Timing) -> Presence {
        Presence {
            timing,
            phase: Phase::Hidden,
            linger: AutoClose::new(),
        }
    }

    pub fn retime(&mut self, timing: Timing) {
        self.timing = timing;
    }

    pub fn coming(&self) -> bool {
        matches!(self.phase, Phase::Coming { .. })
    }

    pub fn since(&self) -> Option<Ms> {
        match self.phase {
            Phase::Shown { since } | Phase::Staying { since, .. } => Some(since),
            Phase::Hidden | Phase::Coming { .. } | Phase::Leaving { .. } => None,
        }
    }

    pub fn shown(&self) -> bool {
        matches!(self.phase, Phase::Shown { .. } | Phase::Staying { .. })
    }

    pub fn leaving(&self) -> bool {
        matches!(self.phase, Phase::Leaving { .. })
    }

    pub fn mounted(&self) -> bool {
        self.shown() || self.leaving()
    }

    pub fn wake_at(&self) -> Option<Ms> {
        match self.phase {
            Phase::Hidden => None,
            Phase::Coming { at } => Some(at),
            Phase::Shown { .. } => self.linger.wake_at(),
            Phase::Staying { until, .. } | Phase::Leaving { until } => Some(until),
        }
    }

    pub fn on(&mut self, input: Input, now: Ms) -> Vec<Effect> {
        match input {
            Input::Show => self.show(now),
            Input::ShowNow => match self.phase {
                Phase::Hidden | Phase::Coming { .. } => self.enter(now),
                Phase::Shown { .. } | Phase::Staying { .. } | Phase::Leaving { .. } => {
                    self.show(now)
                }
            },
            Input::Hide => self.hide(now),
            Input::Hold(hold, on) => {
                self.linger.on(auto_close::Input::Hold(hold, on), now);
                Vec::new()
            }
            Input::Wake => self.wake(now),
        }
    }

    fn show(&mut self, now: Ms) -> Vec<Effect> {
        match self.phase {
            Phase::Hidden if self.timing.delay > Ms::ZERO => {
                self.phase = Phase::Coming {
                    at: now.after(self.timing.delay),
                };
                Vec::new()
            }
            Phase::Hidden | Phase::Leaving { .. } => self.enter(now),
            Phase::Shown { .. } => {
                self.linger_from(now);
                Vec::new()
            }
            Phase::Staying { since, .. } => {
                self.phase = Phase::Shown { since };
                if !self.linger.is_on() {
                    self.linger_from(now);
                }
                Vec::new()
            }
            Phase::Coming { .. } => Vec::new(),
        }
    }

    fn enter(&mut self, now: Ms) -> Vec<Effect> {
        self.phase = Phase::Shown { since: now };
        self.linger_from(now);
        vec![Effect::Entered]
    }

    fn linger_from(&mut self, now: Ms) {
        if let Some(after) = self.timing.linger {
            self.linger.on(auto_close::Input::Start { after }, now);
        }
    }

    fn hide(&mut self, now: Ms) -> Vec<Effect> {
        match self.phase {
            Phase::Coming { .. } => {
                self.phase = Phase::Hidden;
                Vec::new()
            }
            Phase::Shown { since } => {
                let until = since
                    .after(self.timing.at_least)
                    .max(now.after(self.timing.grace));
                if until > now {
                    self.phase = Phase::Staying { since, until };
                    Vec::new()
                } else {
                    self.leave(now)
                }
            }
            Phase::Hidden | Phase::Staying { .. } | Phase::Leaving { .. } => Vec::new(),
        }
    }

    fn leave(&mut self, now: Ms) -> Vec<Effect> {
        self.linger.on(auto_close::Input::Stop, now);
        if self.timing.exit > Ms::ZERO {
            self.phase = Phase::Leaving {
                until: now.after(self.timing.exit),
            };
            vec![Effect::Leaving]
        } else {
            self.phase = Phase::Hidden;
            vec![Effect::Leaving, Effect::Gone]
        }
    }

    fn wake(&mut self, now: Ms) -> Vec<Effect> {
        match self.phase {
            Phase::Coming { at } if at <= now => self.enter(now),
            Phase::Shown { .. } => {
                if self.linger.on(auto_close::Input::Wake, now).is_empty() {
                    Vec::new()
                } else {
                    self.hide(now)
                }
            }
            Phase::Staying { until, .. } if until <= now => self.leave(now),
            Phase::Leaving { until } if until <= now => {
                self.phase = Phase::Hidden;
                vec![Effect::Gone]
            }
            Phase::Hidden
            | Phase::Coming { .. }
            | Phase::Staying { .. }
            | Phase::Leaving { .. } => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
