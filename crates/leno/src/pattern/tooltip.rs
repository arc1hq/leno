// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::behavior::group::Group;
use crate::behavior::hover::{self, Delays, Hover, Part, Seen};
use crate::{Handle, Ms, Point, Reason, Rect, Side};

pub const OPEN_DELAY: Ms = Ms(600);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Places {
    pub side: Side,
    pub trigger: Rect,
    pub popup: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<T, P> {
    Enter(T, P),
    Leave(T),
    Move(Point),
    EnterPopup,
    LeavePopup,
    Focus(T, P),
    Blur(T),
    Press,
    Escape,
    Wake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    pub instant: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip<T, P> {
    handle: Handle<T, P>,
    hover: Hover,
    group: Group<T>,
    hovered: Option<T>,
    pressed: Option<T>,
}

impl<T: Clone + PartialEq, P> Default for Tooltip<T, P> {
    fn default() -> Tooltip<T, P> {
        let delays = Delays {
            open: OPEN_DELAY,
            close: Ms::ZERO,
        };
        Tooltip {
            handle: Handle::new(),
            hover: Hover::new(delays).safe(),
            group: Group::new(),
            hovered: None,
            pressed: None,
        }
    }
}

impl<T: Clone + PartialEq, P> Tooltip<T, P> {
    pub fn new() -> Tooltip<T, P> {
        Tooltip::default()
    }

    pub fn is_open(&self) -> bool {
        self.handle.is_open()
    }

    pub fn active(&self) -> Option<&T> {
        self.handle.active()
    }

    pub fn payload(&self) -> Option<&P> {
        self.handle.payload()
    }

    pub fn payload_of(&self, id: &T) -> Option<&P> {
        self.handle.payload_of(id)
    }

    pub fn reason(&self) -> Reason {
        self.handle.popup().reason()
    }

    pub fn hovered(&self) -> Option<&T> {
        self.hovered.as_ref()
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.hover.wake_at()
    }

    pub fn tracking(&self) -> bool {
        let hovered = self.is_open() && self.reason() == Reason::TriggerHover;
        hovered || self.hover.tracking()
    }

    pub fn open(&mut self, id: T, payload: P, now: Ms) -> Option<Changed> {
        self.handle.register(id.clone(), payload);
        self.show(id, Reason::Imperative, now, true)
    }

    pub fn close(&mut self, reason: Reason, now: Ms) -> Option<Changed> {
        let closed = self.hide(reason, now, true);
        self.hover.closed();
        closed
    }

    pub fn on(&mut self, input: Input<T, P>, now: Ms, places: Places) -> Option<Changed> {
        match input {
            Input::Enter(id, payload) => {
                self.handle.register(id.clone(), payload);
                self.hovered = Some(id.clone());
                if self.pressed.as_ref() == Some(&id) {
                    return None;
                }
                self.hovering(hover::Input::Enter(Part::Trigger), now, places)
            }
            Input::Leave(id) => {
                if self.pressed.as_ref() == Some(&id) {
                    self.pressed = None;
                }
                if self.hovered.as_ref() != Some(&id) {
                    return None;
                }
                self.hovered = None;
                self.hovering(hover::Input::Leave(Part::Trigger), now, places)
            }
            Input::Move(at) => {
                if self.pressed.is_some() && self.pressed == self.hovered {
                    return None;
                }
                self.hovering(hover::Input::Move(at), now, places)
            }
            Input::EnterPopup => self.hovering(hover::Input::Enter(Part::Popup), now, places),
            Input::LeavePopup => self.hovering(hover::Input::Leave(Part::Popup), now, places),
            Input::Wake => self.hovering(hover::Input::Wake, now, places),
            Input::Focus(id, payload) => {
                self.handle.register(id.clone(), payload);
                self.show(id, Reason::TriggerFocus, now, true)
            }
            Input::Blur(id) => {
                if !self.handle.popup().open_from(&id) {
                    return None;
                }
                self.hide(Reason::FocusOut, now, false)
            }
            Input::Press => {
                self.pressed = self.hovered.clone();
                let on_trigger = self.hovered.is_some() && self.hovered.as_ref() == self.active();
                let reason = if on_trigger {
                    Reason::TriggerPress
                } else {
                    Reason::OutsidePress
                };
                let closed = self.hide(reason, now, true);
                self.hover.closed();
                closed
            }
            Input::Escape => self.hide(Reason::EscapeKey, now, true),
        }
    }

    fn hovering(&mut self, input: hover::Input, now: Ms, places: Places) -> Option<Changed> {
        let seen = Seen {
            open: self.is_open(),
            reason: self.reason(),
            instant: self.group.instant(now),
            side: places.side,
            trigger: places.trigger,
            popup: places.popup,
        };
        let mut changed = None;
        for effect in self.hover.on(input, now, seen) {
            let step = match effect {
                hover::Effect::Open => self
                    .hovered
                    .clone()
                    .and_then(|id| self.show(id, Reason::TriggerHover, now, false)),
                hover::Effect::Close => self.hide(Reason::TriggerHover, now, false),
            };
            changed = step.or(changed);
        }
        changed
    }

    fn show(&mut self, id: T, reason: Reason, now: Ms, instant: bool) -> Option<Changed> {
        let change = self.handle.ask_open(id.clone(), reason)?;
        let join = self.group.open(id, now);
        let instant = instant || join.instant;
        self.handle
            .apply(if instant { change.instant() } else { change });
        Some(Changed { instant })
    }

    fn hide(&mut self, reason: Reason, now: Ms, dismissed: bool) -> Option<Changed> {
        let instant = dismissed || self.handle.popup().instant();
        let change = self.handle.ask_close(reason)?;
        if let Some(id) = &change.trigger {
            self.group.close(id, now);
        }
        self.handle
            .apply(if instant { change.instant() } else { change });
        self.hover.closed();
        Some(Changed { instant })
    }
}

#[cfg(test)]
mod tests;
