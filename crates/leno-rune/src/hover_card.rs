//! Content that opens beside a link or avatar while the pointer rests on it or
//! the keyboard focuses it. One [`HoverCard`] serves any number of triggers.
//! Opening and closing need [`HoverCard::poll`] in the runtime's poll hook.

use std::time::Duration;

use leno::pattern::card::{Card, DELAYS, Input, Place};
use leno::{Ms, Reason};
use rune::{Align, El, Key, KeyEvent, PointerEvent, Side, Transition, Tx, col, el};

use crate::tooltip::{LEAVE, places};

#[derive(Clone, Debug)]
pub struct HoverCard {
    id: String,
    card: Card<String, ()>,
    /// The way Tab is leaving the card, for the stop at that end of it.
    leaving: Option<Leaving>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaving {
    Back,
    On,
}

/// A closed card. `id` is the card's key.
pub fn new(id: impl Into<String>) -> HoverCard {
    HoverCard::new(id)
}

impl HoverCard {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            card: Card::new(),
            leaving: None,
        }
    }

    /// The card's key.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_open(&self) -> bool {
        self.card.is_open()
    }

    /// The key of the trigger whose card is open.
    pub fn active(&self) -> Option<&str> {
        self.card.active().map(String::as_str)
    }

    pub fn shows(&self, key: &str) -> bool {
        self.active() == Some(key)
    }

    pub fn reason(&self) -> Reason {
        self.card.reason()
    }

    /// Hide the card and cancel a pending one. It stays closed until the
    /// pointer or keyboard focus arrives again.
    pub fn close(&mut self, reason: Reason, tx: &mut Tx) {
        if self.card.dismiss(reason) {
            tx.animated();
        }
    }

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        self.card
            .wake_at()
            .is_some_and(|due| due <= Ms::secs(tx.clock()))
            && self.send(Input::Wake, Place::default(), tx)
    }

    /// Whether the pointer left the trigger of a hovered card and may be on
    /// its way to the card.
    fn reaching(&self) -> bool {
        self.is_open()
            && self.reason() == Reason::TriggerHover
            && self.card.hovered().is_none()
            && !self.card.on_card()
    }

    fn send(&mut self, input: Input<String>, place: Place, tx: &mut Tx) -> bool {
        if let Input::Enter(key, _) | Input::Focus(key, _) = &input {
            self.card.register(key.clone(), ());
        }
        let reaching = self.reaching();
        let changed = self.card.on(input, Ms::secs(tx.clock()), place);
        if changed {
            tx.animated();
        }
        if let Some(due) = self.card.wake_at() {
            tx.wake_at(due.as_secs());
        }
        changed || reaching != self.reaching()
    }

    fn handle(&mut self, input: Input<String>, place: Place, tx: &mut Tx) {
        if !self.send(input, place, tx) {
            tx.live_only();
        }
    }

    fn body_key(&self) -> String {
        format!("{}:body", self.id)
    }

    /// The card sits at the end of the page's Tab order, so Tab is led from
    /// the trigger into it.
    fn enter(&mut self, key: &str, event: &KeyEvent, tx: &mut Tx) -> bool {
        if !plain_tab(event) || event.mods.shift || tx.focused() != Some(key) || !self.shows(key) {
            return false;
        }
        if self.leaving.take() == Some(Leaving::On) {
            return false;
        }
        tx.focus_next_in(self.body_key(), true);
        true
    }

    /// Focus went past an end of the card: to the trigger, or to whatever
    /// follows the trigger.
    fn leave(&mut self, end: Leaving, tx: &mut Tx) {
        let Some(key) = self.active().map(str::to_owned) else {
            return tx.live_only();
        };
        if end == Leaving::Back && self.leaving.take() != Some(Leaving::Back) {
            tx.focus_next_in(self.body_key(), true);
            return;
        }
        tx.focus(key, true);
        if end == Leaving::On {
            self.leaving = Some(end);
            tx.send_key(Key::Tab.into());
        }
    }

    fn trigger_key(&self, key: &str) -> String {
        format!("{}:{key}", self.id)
    }

    fn place(&self, key: &str) -> Place {
        if !self.shows(key) {
            return Place::default();
        }
        let (side, trigger, popup) = places(&self.id, &self.trigger_key(key), leno::Side::Bottom);
        Place {
            side,
            trigger,
            popup,
        }
    }

    /// Wrap a control without changing its size or position. `key` is the
    /// control's own key and must be unique among this card's triggers.
    pub fn trigger<S: 'static>(
        &self,
        key: &str,
        control: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let place = self.place(key);
        let gone = bind.clone();
        let enter = bind.clone();
        let send = move |s: &mut S, input, tx: &mut Tx| bind(s).handle(input, place, tx);
        let name = key.to_owned();
        // Moves size, margins, flex and position from the control to the wrapper.
        let (_, _, wrapper, control) = control.wrap_scroll_area((file!(), line!(), column!()));
        wrapper
            .key(self.trigger_key(key))
            .child(control)
            .hover_delays(Duration::ZERO, LEAVE)
            .on_hover_change({
                let (send, name) = (send.clone(), name.clone());
                move |s, inside, tx| {
                    let input = if inside {
                        Input::Enter(name.clone(), DELAYS)
                    } else {
                        Input::Leave(name.clone())
                    };
                    send(s, input, tx);
                }
            })
            .on_pointer_move_local({
                let send = send.clone();
                move |s, p, tx| track(&send, s, p, tx)
            })
            .on_focus_within_change({
                let name = name.clone();
                move |s, inside, tx| {
                    if !inside {
                        send(s, Input::Blur(name.clone()), tx);
                    } else if tx.focus_visible() {
                        send(s, Input::Focus(name.clone(), DELAYS), tx);
                    } else {
                        tx.live_only();
                    }
                }
            })
            .chain_on_key({
                let name = name.clone();
                move |s: &mut S, event, tx| enter(s).enter(&name, event, tx)
            })
            .on_unmount(move |s: &mut S, tx| {
                let card = gone(s);
                if card.shows(&name) {
                    card.close(Reason::Imperative, tx);
                } else {
                    tx.live_only();
                }
            })
    }

    /// Fill `card` with `content` and anchor it to the trigger named `key`. Add the result as a child
    /// of that trigger's wrapper only while [`Self::shows`] is true for it.
    ///
    /// The card may hold controls. Tab reaches them from the trigger.
    pub fn surface<S: 'static>(
        &self,
        key: &str,
        card: El,
        content: El,
        (side, gap): (Side, f32),
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let place = self.place(key);
        let send = {
            let bind = bind.clone();
            move |s: &mut S, input, tx: &mut Tx| bind(s).handle(input, place, tx)
        };
        let mut owner = el()
            .key(format!("{}:portal", self.id))
            .absolute(0.0, 0.0)
            .size(0.0, 0.0);
        if self.reaching() {
            let send = send.clone();
            let reach = el()
                .key(format!("{}:reach", self.id))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .a11y_hidden()
                .transition(Transition::none())
                .hover_passes_below()
                .wheel_passes_below()
                .on_pointer_move_local(move |s, p, tx| track(&send, s, p, tx));
            owner = crate::overlay::mount(owner, reach);
        }
        let end = |end: Leaving| {
            let bind = bind.clone();
            el().key(format!("{}:{end:?}", self.id))
                .absolute(0.0, 0.0)
                .size(1.0, 1.0)
                .focusable(true)
                .no_focus_ring()
                .a11y_hidden()
                .on_focus_change(move |s: &mut S, focused, tx| {
                    if focused {
                        bind(s).leave(end, tx);
                    } else {
                        tx.live_only();
                    }
                })
        };
        let body = col()
            .key(self.body_key())
            .w_full()
            .child(content)
            .child(end(Leaving::On));
        let back = bind.clone();
        let card = card
            .child(end(Leaving::Back))
            .child(body)
            .key(&self.id)
            .chain_on_key(move |s: &mut S, event, tx| {
                back(s).leaving = (plain_tab(event) && event.mods.shift).then_some(Leaving::Back);
                tx.live_only();
                false
            })
            .role("group")
            .anchored_fit(self.trigger_key(key), side, Align::Center, gap)
            .focus_return(key)
            .on_escape(move |s: &mut S, tx| bind(s).close(Reason::EscapeKey, tx))
            .hover_delays(Duration::ZERO, LEAVE)
            .on_hover_change({
                let send = send.clone();
                move |s, inside, tx| {
                    let input = if inside {
                        Input::EnterCard
                    } else {
                        Input::LeaveCard
                    };
                    send(s, input, tx);
                }
            })
            .on_pointer_move_local(move |s, p, tx| track(&send, s, p, tx));
        crate::overlay::mount(owner, card)
    }
}

fn plain_tab(event: &KeyEvent) -> bool {
    let mods = event.mods;
    event.key == Key::Tab && !(mods.cmd || mods.ctrl || mods.alt)
}

fn track<S>(
    send: &impl Fn(&mut S, Input<String>, &mut Tx),
    s: &mut S,
    p: PointerEvent,
    tx: &mut Tx,
) {
    if p.touch() {
        tx.live_only();
    } else {
        send(s, Input::Move([p.window_x, p.window_y]), tx);
    }
}
