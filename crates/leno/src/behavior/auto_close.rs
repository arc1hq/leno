// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/auto-close.md")]

use crate::Ms;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Hover,
    Focus,
    Window,
    Aside,
}

impl Hold {
    fn bit(self) -> u8 {
        match self {
            Hold::Hover => 1,
            Hold::Focus => 2,
            Hold::Window => 4,
            Hold::Aside => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Start { after: Ms },
    Hold(Hold, bool),
    Stop,
    Wake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Timer {
    Off,
    Runs { due: Ms },
    Held { left: Ms },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoClose {
    full: Ms,
    timer: Timer,
    holds: u8,
}

impl Default for AutoClose {
    fn default() -> AutoClose {
        AutoClose {
            full: Ms::ZERO,
            timer: Timer::Off,
            holds: 0,
        }
    }
}

impl AutoClose {
    pub fn new() -> AutoClose {
        AutoClose::default()
    }

    pub fn held(&self) -> bool {
        self.holds != 0
    }

    pub fn is_on(&self) -> bool {
        match self.timer {
            Timer::Runs { .. } | Timer::Held { .. } => true,
            Timer::Off => false,
        }
    }

    pub fn wake_at(&self) -> Option<Ms> {
        match self.timer {
            Timer::Runs { due } => Some(due),
            Timer::Off | Timer::Held { .. } => None,
        }
    }

    pub fn on(&mut self, input: Input, now: Ms) -> Vec<Effect> {
        match input {
            Input::Start { after } => {
                self.full = after;
                self.timer = if self.held() {
                    Timer::Held { left: after }
                } else {
                    Timer::Runs {
                        due: now.after(after),
                    }
                };
                Vec::new()
            }
            Input::Hold(hold, on) => {
                let was = self.held();
                if on {
                    self.holds |= hold.bit();
                } else {
                    self.holds &= !hold.bit();
                }
                self.timer = match (self.timer, was, self.held()) {
                    (Timer::Runs { due }, false, true) => {
                        let left = due.since(now);
                        Timer::Held {
                            left: if left > Ms::ZERO { left } else { self.full },
                        }
                    }
                    (Timer::Held { left }, true, false) => Timer::Runs {
                        due: now.after(left),
                    },
                    (timer @ (Timer::Off | Timer::Runs { .. } | Timer::Held { .. }), _, _) => timer,
                };
                Vec::new()
            }
            Input::Stop => {
                self.timer = Timer::Off;
                Vec::new()
            }
            Input::Wake => match self.timer {
                Timer::Runs { due } if due <= now => {
                    self.timer = Timer::Off;
                    vec![Effect::Close]
                }
                Timer::Off | Timer::Runs { .. } | Timer::Held { .. } => Vec::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests;
