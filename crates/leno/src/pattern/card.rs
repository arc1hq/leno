// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::behavior::hover::{Delays, Effect, Hover, Input as Pointer, Part, Seen};
use crate::{Handle, Ms, Point, Reason, Rect, Side};

pub const DELAYS: Delays = Delays {
    open: Ms(600),
    close: Ms(300),
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub side: Side,
    pub trigger: Rect,
    pub popup: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<T> {
    Enter(T, Delays),
    Leave(T),
    EnterCard,
    LeaveCard,
    Move(Point),
    Focus(T, Delays),
    Blur(T),
    Wake,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card<T, P> {
    handle: Handle<T, P>,
    hover: Hover,
    hovered: Option<T>,
    focused: Option<T>,
    held_off: bool,
    on_popup: bool,
    focus_due: Option<Ms>,
    blur_due: Option<Ms>,
    close_delay: Ms,
}

impl<T, P> Default for Card<T, P> {
    fn default() -> Card<T, P> {
        Card {
            handle: Handle::default(),
            hover: Hover::new(DELAYS).safe(),
            hovered: None,
            focused: None,
            held_off: false,
            on_popup: false,
            focus_due: None,
            blur_due: None,
            close_delay: DELAYS.close,
        }
    }
}

impl<T: Clone + PartialEq, P> Card<T, P> {
    pub fn new() -> Card<T, P> {
        Card::default()
    }

    pub fn is_open(&self) -> bool {
        self.handle.is_open()
    }

    pub fn active(&self) -> Option<&T> {
        self.handle.active().filter(|_| self.is_open())
    }

    pub fn payload(&self) -> Option<&P> {
        self.handle.payload().filter(|_| self.is_open())
    }

    pub fn reason(&self) -> Reason {
        self.handle.popup().reason()
    }

    pub fn hovered(&self) -> Option<&T> {
        self.hovered.as_ref()
    }

    pub fn on_card(&self) -> bool {
        self.on_popup
    }

    pub fn wake_at(&self) -> Option<Ms> {
        [self.hover.wake_at(), self.focus_due, self.blur_due]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn waits(&self) -> bool {
        self.is_open() || self.wake_at().is_some()
    }

    pub fn register(&mut self, id: T, payload: P) {
        self.handle.register(id, payload);
    }

    pub fn show(&mut self, id: T, payload: P, reason: Reason) -> bool {
        self.handle.register(id.clone(), payload);
        self.focus_due = None;
        self.blur_due = None;
        self.handle.open(id, reason).is_some()
    }

    pub fn focus(&mut self, id: T, payload: P) -> bool {
        self.focused = Some(id.clone());
        self.show(id, payload, Reason::TriggerFocus)
    }

    pub fn dismiss(&mut self, reason: Reason) -> bool {
        self.held_off = self.hovered.is_some();
        self.close(reason)
    }

    pub fn close(&mut self, reason: Reason) -> bool {
        self.hover.closed();
        // A card that is gone never reports that the pointer left it.
        self.on_popup = false;
        self.focus_due = None;
        self.blur_due = None;
        self.handle.close(reason).is_some()
    }

    pub fn on(&mut self, input: Input<T>, now: Ms, place: Place) -> bool {
        let before = (self.is_open(), self.active().cloned());
        match input {
            Input::Enter(id, delays) => {
                self.held_off = false;
                self.hover.set_delays(delays);
                self.close_delay = delays.close;
                self.hovered = Some(id);
                self.blur_due = None;
                self.point(Pointer::Enter(Part::Trigger), now, place);
            }
            Input::Leave(id) => {
                if self.hovered.as_ref() == Some(&id) {
                    self.hovered = None;
                    self.held_off = false;
                    self.point(Pointer::Leave(Part::Trigger), now, place);
                }
            }
            Input::EnterCard => {
                self.on_popup = true;
                self.blur_due = None;
                self.point(Pointer::Enter(Part::Popup), now, place);
            }
            Input::LeaveCard => {
                self.on_popup = false;
                self.point(Pointer::Leave(Part::Popup), now, place);
                self.blurred(now);
            }
            Input::Move(at) => {
                if !self.held_off {
                    self.point(Pointer::Move(at), now, place);
                }
            }
            Input::Focus(id, delays) => {
                self.close_delay = delays.close;
                self.focused = Some(id.clone());
                self.blur_due = None;
                if self.is_open() || delays.open == Ms::ZERO {
                    self.handle.open(id, Reason::TriggerFocus);
                } else {
                    self.focus_due = Some(now.after(delays.open));
                }
            }
            Input::Blur(id) => {
                if self.focused.as_ref() == Some(&id) {
                    self.focused = None;
                    self.focus_due = None;
                    self.blurred(now);
                }
            }
            Input::Wake => self.wake(now, place),
        }
        (self.is_open(), self.active().cloned()) != before
    }

    fn seen(&self, place: Place) -> Seen {
        Seen {
            open: self.is_open(),
            reason: self.reason(),
            instant: false,
            side: place.side,
            trigger: place.trigger,
            popup: place.popup,
        }
    }

    fn point(&mut self, input: Pointer, now: Ms, place: Place) {
        let effects = self.hover.on(input, now, self.seen(place));
        self.follow(&effects);
    }

    fn follow(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::Open => {
                    if let Some(id) = self.hovered.clone() {
                        self.handle.open(id, Reason::TriggerHover);
                    }
                }
                Effect::Close => {
                    self.close(Reason::TriggerHover);
                }
            }
        }
    }

    fn blurred(&mut self, now: Ms) {
        let held = self.focused.is_some() || self.on_popup;
        if self.is_open() && self.reason() == Reason::TriggerFocus && !held {
            self.blur_due = Some(now.after(self.close_delay));
        }
    }

    fn wake(&mut self, now: Ms, place: Place) {
        let effects = self.hover.on(Pointer::Wake, now, self.seen(place));
        self.follow(&effects);
        if self.focus_due.is_some_and(|due| due <= now) {
            self.focus_due = None;
            if let Some(id) = self.focused.clone() {
                self.handle.open(id, Reason::TriggerFocus);
            }
        }
        if self.blur_due.is_some_and(|due| due <= now) {
            self.blur_due = None;
            let held = self.focused.is_some() || self.on_popup;
            if self.reason() == Reason::TriggerFocus && !held {
                self.close(Reason::TriggerFocus);
            }
        }
    }
}

#[cfg(test)]
mod tests;
