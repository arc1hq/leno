//! Brief messages stacked in a corner of the window. Keep one [`Toasts`] in
//! app state, add messages from any handler and place a
//! [`Toasts::card`] for each one [`Toasts::placed`] describes inside
//! [`Toasts::zone`] and [`Toasts::region`].
//!
//! Timers need [`Toasts::poll`] in the runtime's poll hook. Pass key presses to
//! [`Toasts::jump`] and window activity to [`Toasts::window`].

mod gestures;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::time::Duration;

use leno::behavior::swipe::Swipe;
use leno::pattern::toast::{self as pattern, Add, Effect, Focus, Input, Layout, Reason, Update};
use leno::{Ms, Status};
use rune::{El, Key, KeyEvent, Live, LiveRegion, Tx, memo};

pub use leno::pattern::toast::{Direction, LIMIT, Pose, Priority, SWIPE, Stack, TIMEOUT};

/// How long a leaving toast stays mounted.
pub const EXIT: Ms = Ms(500);
const PREFIX: &str = "toast-";
const REGION: &str = "toasts";
const ZONE: &str = "toasts-hover";
const PULSE: f32 = 1.04;
const PULSE_HOLD: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plain,
    Success,
    Error,
    /// Work in progress. The toast stays until it is settled or closed.
    Loading,
}

/// One message.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Toast {
    pub title: String,
    pub description: Option<String>,
    pub kind: Kind,
    pub priority: Priority,
    pub action: Option<String>,
    timeout: Option<Ms>,
    id: Option<String>,
}

impl Toast {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            kind: Kind::Plain,
            priority: Priority::Low,
            action: None,
            timeout: None,
            id: None,
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// High priority interrupts a screen reader. Keep it for failures.
    pub fn priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    /// Close after this many seconds instead of five. Zero keeps the toast open.
    pub fn timeout(mut self, seconds: f64) -> Self {
        self.timeout = Some(Ms::secs(seconds));
        self
    }

    /// Offer one action, such as Undo.
    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }

    /// Adding a toast with the id of an open one replaces it in place.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The title and description as one announcement.
    pub fn words(&self) -> String {
        match &self.description {
            Some(description) => format!("{}. {description}", self.title),
            None => self.title.clone(),
        }
    }
}

/// One toast's content and resting place, front first.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    pub id: &'a str,
    pub toast: &'a Toast,
    pub pose: Pose,
    /// Paint order. The front toast is on top.
    pub order: i16,
    pub closing: bool,
    /// Closing or past the limit, so it takes no input.
    pub away: bool,
}

/// Every open toast in one window.
#[derive(Debug)]
pub struct Toasts {
    store: pattern::Toasts<Toast>,
    /// The key focused before F6 moved into the stack.
    back: Option<String>,
    /// The toast that contains focus.
    holding: Option<String>,
    swipe: Option<(String, Swipe)>,
    drags: HashMap<String, Live<[f32; 2]>>,
    pulses: HashMap<String, Live<f32>>,
}

impl Default for Toasts {
    fn default() -> Self {
        Self::new()
    }
}

fn now(tx: &Tx) -> Ms {
    Ms::secs(tx.clock())
}

fn card_key(id: &str) -> String {
    format!("{PREFIX}{id}")
}

fn close_key(id: &str) -> String {
    format!("{PREFIX}{id}-close")
}

fn body_key(id: &str) -> String {
    format!("{PREFIX}{id}-body")
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            store: pattern::Toasts::new().exit(EXIT),
            back: None,
            holding: None,
            swipe: None,
            drags: HashMap::new(),
            pulses: HashMap::new(),
        }
    }

    /// Whether nothing is open or still leaving.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// Whether the toast is open. A closing one is not.
    pub fn is_open(&self, id: &str) -> bool {
        self.store.is_live(id)
    }

    pub fn get(&self, id: &str) -> Option<&Toast> {
        self.store.get(id)
    }

    /// Whether the pointer or keyboard focus has fanned the stack out.
    pub fn expanded(&self) -> bool {
        self.store.expanded()
    }

    /// Show a toast in front of the others and return its id. The id of an open
    /// toast replaces that toast in place and restarts its timer.
    pub fn add(&mut self, toast: Toast, tx: &mut Tx) -> String {
        let repeat = toast.id.as_deref().is_some_and(|id| self.store.is_live(id));
        let add = Add {
            id: toast.id.clone(),
            loading: toast.kind == Kind::Loading,
            priority: toast.priority,
            timeout: toast.timeout,
            data: toast,
        };
        let (id, effects) = self.store.add(add, now(tx));
        self.perform(effects, tx);
        if repeat {
            self.pulse(&id).pulse(PULSE, 1.0, PULSE_HOLD);
        } else {
            self.drags.insert(id.clone(), Live::new([0.0, 0.0]));
            self.pulses.insert(id.clone(), Live::new(1.0));
        }
        tx.animated();
        id
    }

    /// Show a toast that waits for [`Self::settle`].
    pub fn loading(&mut self, toast: Toast, tx: &mut Tx) -> String {
        self.add(toast.kind(Kind::Loading), tx)
    }

    /// Replace a loading toast with its outcome and start its timer. Does
    /// nothing once the toast is closed.
    pub fn settle(&mut self, id: &str, toast: Toast, tx: &mut Tx) {
        let input = Input::Settle {
            id: id.to_owned(),
            timeout: toast.timeout,
            priority: toast.priority,
            data: toast,
        };
        self.send(input, tx);
    }

    /// Change an open toast. It is announced again only when its text changes,
    /// and its timer restarts only when its timeout does.
    pub fn update(&mut self, id: &str, change: impl FnOnce(&mut Toast), tx: &mut Tx) {
        let Some(before) = self.store.get(id).filter(|_| self.store.is_live(id)) else {
            return;
        };
        let mut after = before.clone();
        change(&mut after);
        let said = before.words() != after.words();
        let update = Update {
            loading: Some(after.kind == Kind::Loading),
            priority: Some(after.priority),
            timeout: (after.timeout != before.timeout).then_some(after.timeout),
            data: Some(after),
        };
        let mut effects = self.store.on(Input::Update(id.to_owned(), update), now(tx));
        if !said {
            effects.retain(|effect| !matches!(effect, Effect::Announce { .. }));
        }
        self.perform(effects, tx);
    }

    pub fn close(&mut self, id: &str, tx: &mut Tx) {
        self.send(Input::Close(id.to_owned(), Reason::Imperative), tx);
    }

    pub fn close_all(&mut self, tx: &mut Tx) {
        self.send(Input::CloseAll(Reason::Imperative), tx);
    }

    /// Pause every timer while the window is in the background.
    pub fn window(&mut self, active: bool, tx: &mut Tx) {
        self.send(Input::Window(active), tx);
    }

    /// Move focus from the page to the front toast on F6. Tabbing out of the
    /// stack, or closing its last toast, returns it.
    pub fn jump(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = key.mods;
        if key.key != Key::Function(6)
            || mods.shift
            || mods.cmd
            || mods.ctrl
            || mods.alt
            || self.store.front().is_none()
            || tx.focus_within(ZONE)
        {
            return false;
        }
        self.back = tx.focused().map(str::to_owned);
        self.send(Input::Jump, tx);
        true
    }

    /// Close due toasts and drop ones that have left. Returns whether the view changed.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        if self.store.is_empty() {
            return false;
        }
        let expanded = self.store.expanded();
        let effects = self.store.on(Input::Wake, now(tx));
        let mut changed = effects
            .iter()
            .any(|effect| matches!(effect, Effect::Closed { .. } | Effect::Removed(_)));
        self.perform(effects, tx);
        changed |= self.wake_swipe(tx) || expanded != self.store.expanded();
        if changed {
            tx.animated();
        }
        changed
    }

    /// Where each toast rests, front first, and the height of the hover area.
    /// `estimate` is a toast's height until [`Self::body`] has been measured.
    pub fn placed(&self, stack: Stack, estimate: f32) -> (Vec<Placed<'_>>, f32) {
        let shown = self.store.shown();
        let Layout { poses, extent } = stack.layout(&shown, self.store.expanded(), |id| {
            memo::layout_size(&body_key(id)).map_or(estimate, |size| size[1])
        });
        let count = shown.len();
        let placed = shown
            .iter()
            .zip(poses)
            .enumerate()
            .map(|(at, (s, pose))| Placed {
                id: s.id,
                toast: s.data,
                pose,
                order: i16::try_from(count - at).unwrap_or(i16::MAX),
                closing: s.closing,
                away: s.closing || s.limited,
            })
            .collect();
        (placed, extent)
    }

    /// The live offset of a toast under a swipe. Bind it to an element around the card.
    pub fn offset(&self, id: &str) -> Live<[f32; 2]> {
        self.drags
            .get(id)
            .cloned()
            .unwrap_or_else(|| Live::new([0.0, 0.0]))
    }

    /// The live scale that acknowledges a repeated toast.
    pub fn pulse(&self, id: &str) -> Live<f32> {
        self.pulses
            .get(id)
            .cloned()
            .unwrap_or_else(|| Live::new(1.0))
    }

    /// Bind the element that holds the cards. Make it as tall as
    /// [`Self::placed`] reports. The stack fans out while the pointer is over it.
    pub fn zone<S: 'static>(
        &self,
        content: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        content
            .key(ZONE)
            .on_hover_change(move |s: &mut S, over, tx| {
                if !bind(s).hold(Input::Hover(over), tx) {
                    tx.live_only();
                }
            })
    }

    /// Mount the positioned and labeled stack in the view's overlay.
    pub fn region<S: 'static>(
        &self,
        content: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let region = content.key(REGION).role("region").on_focus_within_change(
            move |s: &mut S, inside, tx| {
                if !inside {
                    bind(s).back = None;
                }
                tx.live_only();
            },
        );
        crate::overlay::surface(REGION, region)
    }

    /// Bind one card. Give it a focus ring and draw it at its [`Placed::pose`].
    /// It is dismissed by a swipe in one of `directions`.
    pub fn card<S: 'static>(
        &self,
        placed: &Placed<'_>,
        element: El,
        directions: &[Direction],
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let id = placed.id;
        let card = element
            .key(card_key(id))
            .role("group")
            .label(placed.toast.title.clone())
            .description(placed.toast.description.clone().unwrap_or_default());
        if placed.away {
            return card.inert().a11y_hidden();
        }
        let held = self.holding.as_deref() == Some(id) || self.store.focused() == Some(id);
        let card = gestures::bind(card, id, directions, bind.clone())
            .focusable(true)
            .on_key({
                let (bind, id) = (bind.clone(), id.to_owned());
                move |s: &mut S, event: &KeyEvent, tx| bind(s).key(&id, event, tx)
            })
            .on_focus_within_change({
                let (bind, id) = (bind.clone(), id.to_owned());
                move |s: &mut S, inside, tx| bind(s).focused(&id, inside, tx)
            });
        if !held {
            return card;
        }
        let id = id.to_owned();
        card.on_escape(move |s: &mut S, tx| {
            bind(s).send(Input::Close(id.clone(), Reason::Escape), tx);
        })
    }

    /// Key a card's content so its height is measured. It must keep its own
    /// height while the card is shorter.
    pub fn body(&self, id: &str, content: El) -> El {
        content.key(body_key(id))
    }

    pub fn close_button<S: 'static>(
        &self,
        id: &str,
        content: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let key = close_key(id);
        let id = id.to_owned();
        crate::button::bind(content.key(key), Status::Enabled, move |s: &mut S, tx| {
            bind(s).send(Input::Close(id.clone(), Reason::ClosePress), tx);
        })
    }

    /// The key for a toast's action button.
    pub fn action_key(id: &str) -> String {
        format!("{PREFIX}{id}-action")
    }

    fn send(&mut self, input: Input<Toast>, tx: &mut Tx) {
        let effects = self.store.on(input, now(tx));
        self.perform(effects, tx);
        tx.animated();
    }

    /// Returns whether the stack expanded or collapsed.
    fn hold(&mut self, input: Input<Toast>, tx: &mut Tx) -> bool {
        let was = self.store.expanded();
        let effects = self.store.on(input, now(tx));
        self.perform(effects, tx);
        let changed = was != self.store.expanded();
        if changed {
            tx.animated();
        }
        changed
    }

    fn focused(&mut self, id: &str, inside: bool, tx: &mut Tx) {
        if !inside {
            self.holding.take_if(|held| held == id);
            self.hold(Input::FocusOut(id.to_owned()), tx);
            return;
        }
        self.holding = Some(id.to_owned());
        if tx.focus_visible() {
            self.hold(Input::FocusIn(id.to_owned()), tx);
        }
    }

    /// Leave the stack for the page when Tab would pass either end of it.
    fn key(&mut self, id: &str, event: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = event.mods;
        if event.key != Key::Tab || mods.cmd || mods.ctrl || mods.alt {
            return false;
        }
        let exit = if mods.shift {
            self.store.front().map(card_key)
        } else {
            self.store
                .shown()
                .iter()
                .rfind(|s| !s.closing && !s.limited)
                .map(|s| close_key(s.id))
        };
        self.hold(Input::FocusIn(id.to_owned()), tx);
        if exit.is_none() || tx.focused() != exit.as_deref() {
            return false;
        }
        let Some(back) = self.back.take() else {
            return false;
        };
        tx.focus(back, true);
        true
    }

    fn perform(&mut self, effects: Vec<Effect>, tx: &mut Tx) {
        for effect in effects {
            match effect {
                Effect::WakeAt(due) => tx.wake_at(due.as_secs()),
                Effect::Announce { id, priority } => {
                    if let Some(toast) = self.store.get(&id) {
                        let how = match priority {
                            Priority::Low => LiveRegion::Polite,
                            Priority::High => LiveRegion::Assertive,
                        };
                        tx.announce(toast.words(), how);
                    }
                }
                Effect::Focus(Focus::Toast(id)) => tx.focus(card_key(&id), true),
                Effect::Focus(Focus::Return) => {
                    if let Some(key) = self.back.take() {
                        tx.focus(key, true);
                    }
                }
                Effect::Closed { .. } => {}
                Effect::Removed(id) => {
                    self.holding.take_if(|held| *held == id);
                    self.drags.remove(&id);
                    self.pulses.remove(&id);
                    self.swipe.take_if(|(on, _)| *on == id);
                }
            }
        }
        if self.store.is_empty() {
            self.back = None;
        }
    }
}
