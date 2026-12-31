// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/hold.md")]

#[cfg(test)]
mod tests;

use crate::{Ms, Point};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Mouse,
    Touch,
    Pen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Pointer { kind: Pointer, id: u64 },
    Key(char),
    Click,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Down { source: Source, at: Point },
    Move { id: u64, to: Point, inside: bool },
    Up(Source),
    Cancel,
    Wake,
    StopRepeating,
    Disabled(bool),
    Dispose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Begin(Source),
    Hold {
        source: Source,
        count: u64,
    },
    Step {
        source: Source,
        count: u64,
    },
    Click(Source),
    End {
        source: Source,
        count: u64,
        held: bool,
        canceled: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    source: Source,
    origin: Point,
    due: Option<Ms>,
    count: u64,
    held: bool,
    inside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Hold,
    Repeat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    mode: Mode,
    pub delay: Ms,
    pub interval: Option<Ms>,
    pub tolerance: f32,
    pub keys: Vec<char>,
    disabled: bool,
    press: Option<Press>,
}

impl Default for Hold {
    fn default() -> Self {
        Self {
            mode: Mode::Hold,
            delay: Ms(500),
            interval: None,
            tolerance: 10.0,
            keys: vec![' ', '\r'],
            disabled: false,
            press: None,
        }
    }
}

impl Hold {
    pub fn repeat() -> Self {
        Self {
            mode: Mode::Repeat,
            delay: Ms(400),
            interval: Some(Ms(60)),
            ..Self::default()
        }
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.press?.due
    }

    pub fn active(&self) -> Option<Source> {
        self.press.map(|p| p.source)
    }

    pub fn held(&self) -> bool {
        self.press.is_some_and(|p| p.held)
    }

    pub fn on(&mut self, input: Input, now: Ms) -> Vec<Effect> {
        self.on_checked(input, now, |_| true)
    }

    pub fn on_checked(
        &mut self,
        input: Input,
        now: Ms,
        accept_press: impl FnOnce(Source) -> bool,
    ) -> Vec<Effect> {
        match input {
            Input::Disabled(disabled) => {
                self.disabled = disabled;
                if disabled {
                    return self.end(true);
                }
            }
            Input::Dispose => self.press = None,
            Input::Cancel => return self.end(true),
            Input::Down { source, at } => {
                if self.disabled
                    || self.press.is_some()
                    || matches!(source, Source::Key(key) if !self.keys.contains(&key))
                {
                    return vec![];
                }
                if source == Source::Click {
                    return match self.mode {
                        Mode::Hold => vec![Effect::Click(source)],
                        Mode::Repeat => vec![
                            Effect::Step { source, count: 1 },
                            Effect::End {
                                source,
                                count: 1,
                                held: false,
                                canceled: false,
                            },
                        ],
                    };
                }
                if !accept_press(source) {
                    return vec![];
                }
                let step = self.mode == Mode::Repeat
                    && matches!(
                        source,
                        Source::Pointer {
                            kind: Pointer::Mouse,
                            ..
                        } | Source::Key(_)
                    );
                self.press = Some(Press {
                    source,
                    origin: at,
                    due: Some(now.after(self.delay)),
                    count: u64::from(step),
                    held: false,
                    inside: true,
                });
                let mut effects = vec![Effect::Begin(source)];
                if step {
                    effects.push(Effect::Step { source, count: 1 });
                }
                return effects;
            }
            Input::Move { id, to, inside } => {
                if let Some(press) = &mut self.press
                    && matches!(press.source, Source::Pointer { id: active, .. } if active == id)
                {
                    press.inside = inside;
                    if self.mode == Mode::Hold
                        && !press.held
                        && (to[0] - press.origin[0]).hypot(to[1] - press.origin[1]) > self.tolerance
                    {
                        return self.end(true);
                    }
                }
            }
            Input::Up(source) => {
                if self.active() == Some(source) {
                    return self.end(false);
                }
            }
            Input::StopRepeating => {
                if let Some(press) = &mut self.press {
                    press.due = None;
                }
            }
            Input::Wake => {
                if let Some(press) = &mut self.press
                    && press.due.is_some_and(|due| now >= due)
                {
                    press.held = true;
                    press.due = self
                        .interval
                        .filter(|ms| *ms > Ms::ZERO)
                        .map(|ms| now.after(ms));
                    if self.mode == Mode::Hold || press.inside {
                        press.count = press.count.saturating_add(1);
                        let Press { source, count, .. } = *press;
                        return vec![match self.mode {
                            Mode::Hold => Effect::Hold { source, count },
                            Mode::Repeat => Effect::Step { source, count },
                        }];
                    }
                }
            }
        }
        vec![]
    }

    fn end(&mut self, canceled: bool) -> Vec<Effect> {
        let Some(Press {
            source,
            mut count,
            held,
            inside,
            ..
        }) = self.press.take()
        else {
            return vec![];
        };
        let mut effects = vec![];
        let tap = !canceled && !held && inside;
        if self.mode == Mode::Repeat && tap && count == 0 {
            count = 1;
            effects.push(Effect::Step { source, count });
        }
        effects.push(Effect::End {
            source,
            count,
            held,
            canceled,
        });
        if self.mode == Mode::Hold && tap {
            effects.push(Effect::Click(source));
        }
        effects
    }
}
