//! One hint shared by any number of triggers in a view. Keep a [`Tooltip`] in
//! app state, wrap each control with [`Tooltip::trigger`] and mount
//! [`Tooltip::surface`] under the trigger that [`Tooltip::shows`] names.
//! Opening on hover needs [`Tooltip::poll`] in the runtime's poll hook.

#[cfg(test)]
mod tests;

use std::time::Duration;

use leno::pattern::tooltip::{Changed, Input, Places, Tooltip as Pattern};
use leno::{Ms, Reason, Rect};
use rune::{Align, El, EscapeBand, Key, PointerEvent, Side, Transition, Tx, el, memo};

/// Any exit delay makes Rune report a leave when the window loses focus.
pub(crate) const LEAVE: Duration = Duration::from_nanos(1);

#[derive(Clone, Debug)]
pub struct Tooltip {
    id: String,
    state: Pattern<String, ()>,
    instant: bool,
}

/// A closed tooltip. `id` is the bubble's key.
pub fn new(id: impl Into<String>) -> Tooltip {
    Tooltip::new(id)
}

impl Tooltip {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            state: Pattern::new(),
            instant: false,
        }
    }

    /// The bubble's key.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_open(&self) -> bool {
        self.state.is_open()
    }

    /// The key of the trigger whose hint is open.
    pub fn active(&self) -> Option<&str> {
        self.state
            .active()
            .filter(|_| self.is_open())
            .map(String::as_str)
    }

    pub fn shows(&self, key: &str) -> bool {
        self.active() == Some(key)
    }

    pub fn reason(&self) -> Reason {
        self.state.reason()
    }

    /// Hide the hint and cancel a pending open. It stays closed until the
    /// pointer or keyboard focus arrives again.
    pub fn close(&mut self, reason: Reason, tx: &mut Tx) {
        let changed = self.state.close(reason, Ms::secs(tx.clock()));
        self.settle(changed, tx);
    }

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        self.state
            .wake_at()
            .is_some_and(|due| due <= Ms::secs(tx.clock()))
            && self.send(Input::Wake, Places::default(), tx)
    }

    /// Whether the pointer left the trigger of a hovered hint and may be on
    /// its way to the bubble.
    fn reaching(&self) -> bool {
        self.is_open() && self.reason() == Reason::TriggerHover && self.state.hovered().is_none()
    }

    fn send(&mut self, input: Input<String, ()>, places: Places, tx: &mut Tx) -> bool {
        let reaching = self.reaching();
        let changed = self.state.on(input, Ms::secs(tx.clock()), places);
        self.settle(changed, tx);
        changed.is_some() || reaching != self.reaching()
    }

    fn handle(&mut self, input: Input<String, ()>, places: Places, tx: &mut Tx) {
        if !self.send(input, places, tx) {
            tx.live_only();
        }
    }

    fn settle(&mut self, changed: Option<Changed>, tx: &mut Tx) {
        if let Some(Changed { instant }) = changed {
            // An instant hint has no transition of its own to skip.
            if !instant {
                tx.animated();
            } else if !self.instant {
                tx.instant();
            }
            self.instant = instant;
        }
        if let Some(due) = self.state.wake_at() {
            tx.wake_at(due.as_secs());
        }
    }

    fn trigger_key(&self, key: &str) -> String {
        format!("{}:{key}", self.id)
    }

    fn places(&self, key: &str) -> Places {
        if !self.shows(key) {
            return Places::default();
        }
        let (side, trigger, popup) = places(&self.id, &self.trigger_key(key), leno::Side::Top);
        Places {
            side,
            trigger,
            popup,
        }
    }

    /// Wrap a control without changing its size or position. `key` must be
    /// unique among this tooltip's triggers. The wrapper observes a disabled
    /// control too. It replaces an `on_focus_lost` handler on `control`.
    ///
    /// Give the control the hint's text with `El::description` so assistive
    /// technology reads it while the bubble is closed.
    pub fn trigger<S: 'static>(
        &self,
        key: &str,
        control: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let places = self.places(key);
        let send = {
            let bind = bind.clone();
            move |s: &mut S, input, tx: &mut Tx| bind(s).handle(input, places, tx)
        };
        let name = key.to_owned();
        let control = control.on_focus_lost({
            let (send, name) = (send.clone(), name.clone());
            move |s, tx| send(s, Input::Blur(name.clone()), tx)
        });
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
                        Input::Enter(name.clone(), ())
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
            .on_any_press({
                let send = send.clone();
                move |s, _, p, tx| {
                    if p.x >= 0.0 && p.y >= 0.0 && p.x <= p.w && p.y <= p.h {
                        send(s, Input::Press, tx);
                    } else {
                        tx.live_only();
                    }
                }
            })
            .on_key_preview({
                let send = send.clone();
                move |s, event, tx| {
                    let space = matches!(&event.key, Key::Text(text) if text == " ");
                    if space || event.key == Key::Enter {
                        send(s, Input::Press, tx);
                    }
                    false
                }
            })
            .on_focus_within_change(move |s, inside, tx| {
                if !inside {
                    send(s, Input::Blur(name.clone()), tx);
                } else if tx.focus_visible() {
                    send(s, Input::Focus(name.clone(), ()), tx);
                } else {
                    tx.live_only();
                }
            })
    }

    /// Anchor the bubble to the trigger named `key`. Add the result as a child
    /// of that trigger's wrapper only while [`Self::shows`] is true for it.
    pub fn surface<S: 'static>(
        &self,
        key: &str,
        content: El,
        (side, gap): (Side, f32),
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let places = self.places(key);
        let send = {
            let bind = bind.clone();
            move |s: &mut S, input, tx: &mut Tx| bind(s).handle(input, places, tx)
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
        let mut bubble = content
            .key(&self.id)
            .role("tooltip")
            .focusable(false)
            .anchored_fit(self.trigger_key(key), side, Align::Center, gap)
            .wheel_passes_below()
            .escape_band(EscapeBand::TOOLTIP)
            .on_escape(move |s: &mut S, tx| {
                bind(s).handle(Input::Escape, Places::default(), tx);
            })
            .hover_delays(Duration::ZERO, LEAVE)
            .on_hover_change({
                let send = send.clone();
                move |s, inside, tx| {
                    let input = if inside {
                        Input::EnterPopup
                    } else {
                        Input::LeavePopup
                    };
                    send(s, input, tx);
                }
            })
            .on_pointer_move_local({
                let send = send.clone();
                move |s, p, tx| track(&send, s, p, tx)
            })
            .on_any_press(move |s, _, _, tx| send(s, Input::Press, tx));
        if self.instant {
            bubble = bubble.transition(Transition::none());
        }
        crate::overlay::mount(owner, bubble)
    }
}

/// Where an open popup and its trigger were last drawn.
pub(crate) fn places(id: &str, trigger: &str, side: leno::Side) -> (leno::Side, Rect, Rect) {
    let side = memo::anchor_placement(id).map_or(side, |(side, _)| match side {
        Side::Top => leno::Side::Top,
        Side::Bottom => leno::Side::Bottom,
        Side::Left => leno::Side::Left,
        Side::Right => leno::Side::Right,
    });
    let rect = |key| memo::window_layout(key).unwrap_or_default();
    (side, rect(trigger), rect(id))
}

fn track<S>(
    send: &impl Fn(&mut S, Input<String, ()>, &mut Tx),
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
