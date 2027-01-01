// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/popup-controller.md")]

pub mod geometry;
mod interaction;
mod lifecycle;
mod policy;
mod presses;

pub use interaction::{FocusLocation, Interaction, Trigger};
pub use lifecycle::{Animation, AnimationPart, Motion, Session};
pub use policy::*;
pub use presses::{Hit, OutsidePress, Press, PressPlan, PressRouter, Surface};

use crate::behavior::focus::Initial;
use crate::behavior::hover::Delays;
use crate::{Change, Ms, Popup, Reason, Rect};
use geometry::{Placement, Position};
use interaction::Intent;
use lifecycle::Lifecycle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub preset: Preset,
    pub open: Option<bool>,
    pub default_open: bool,
    pub dismissible: bool,
    pub disabled: bool,
    pub hover: Option<Delays>,
    pub modal: Option<ModalEffects>,
    pub presentation: PresentationSetting,
    pub motion: Motion,
    pub initial_focus: Option<Initial>,
    pub return_focus: ReturnMode,
    pub tab: Option<Tab>,
    pub blur: Option<Blur>,
    pub outside: Option<Outside>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            preset: Preset::Popover,
            open: None,
            default_open: false,
            dismissible: true,
            disabled: false,
            hover: None,
            modal: None,
            presentation: PresentationSetting::Default,
            motion: Motion::default(),
            initial_focus: None,
            return_focus: ReturnMode::Now,
            tab: None,
            blur: None,
            outside: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Payload<P> {
    #[default]
    Omitted,
    Set(P),
    Clear,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Open<K, P> {
    pub trigger: Option<K>,
    pub payload: Payload<P>,
    pub anchor: Option<Rect>,
    pub reason: Reason,
    pub source: Source,
    pub by: Opener,
    pub aborted: bool,
}

impl<K, P> Default for Open<K, P> {
    fn default() -> Self {
        Self {
            trigger: None,
            payload: Payload::Omitted,
            anchor: None,
            reason: Reason::Imperative,
            source: Source::Programmatic,
            by: Opener::Imperative,
            aborted: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close<R> {
    pub cause: Cause,
    pub source: Source,
    pub value: Option<R>,
    pub focus: Option<ReturnMode>,
}

impl<R> Close<R> {
    pub fn new(cause: impl Into<Cause>, source: Source) -> Self {
        Self {
            cause: cause.into(),
            source,
            value: None,
            focus: None,
        }
    }
}

impl<R> Default for Close<R> {
    fn default() -> Self {
        Self::new(Reason::Imperative, Source::Programmatic)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request<K, P, R> {
    Payload {
        trigger: Option<K>,
        payload: Option<P>,
        reason: Reason,
        source: Source,
    },
    Open {
        trigger: Option<K>,
        payload: Option<P>,
        reason: Reason,
        source: Source,
    },
    Close(Close<R>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<K, P = (), R = ()> {
    Open(Open<K, P>),
    SetOpen(bool, Reason),
    Toggle(Reason),
    Close(Close<R>),
    Abort(Session),
    Sync(bool),
    EndTick,
    Interact(Interaction<K>),
    Focus,
    Modal(Option<ModalEffects>),
    Bind,
    Unbind,
    Finished(Animation, AnimationPart),
    Wake,
    Destroy,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect<K, P = (), R = ()> {
    Requested(Request<K, P, R>),
    DismissAttempt(Cause, Source),
    Unopened(Reason, Source),
    Changed(bool),
    Settled(Session, Close<R>),
    Complete(bool),
    Layer(LayerPolicy),
    ReleaseLayer,
    FocusTrigger(K),
    InitialFocus(Initial),
    ReturnFocus(ReturnMode, ReturnTargets<K>),
    Tab(TabAction),
    Reposition,
    Animate(Animation),
    Cancel(Animation),
}

struct Step<'a, K, P, R> {
    now: Ms,
    accept: &'a mut dyn FnMut(&Request<K, P, R>) -> bool,
    effects: Vec<Effect<K, P, R>>,
}

impl<K, P, R> Step<'_, K, P, R> {
    fn ask(&mut self, request: Request<K, P, R>) -> bool {
        let accepted = (self.accept)(&request);
        self.effects.push(Effect::Requested(request));
        accepted
    }
}

#[derive(Clone, Debug)]
enum Pending<R> {
    Open(Reason, Opener),
    Close(Close<R>),
}

#[derive(Clone, Debug)]
pub struct PopupController<K, P = (), R = ()> {
    options: Options,
    popup: Popup<K>,
    payload: Option<P>,
    anchor: Option<Rect>,
    opener: Opener,
    intent: Intent<K, P>,
    life: Lifecycle,
    presentation: Presentation,
    small_touch: bool,
    pending: Option<Pending<R>>,
    latest: Option<bool>,
    single_trigger: Option<bool>,
    gone_at_open: Option<K>,
}

impl<K: Clone + PartialEq, P: Clone + PartialEq, R: Clone> PopupController<K, P, R> {
    pub fn new(options: Options) -> Self {
        let open = options.open.unwrap_or(options.default_open);
        let mut popup = Popup::closed();
        popup.apply(Change {
            open,
            trigger: None,
            reason: Reason::None,
            switch: false,
            instant: false,
        });
        Self {
            options,
            popup,
            payload: None,
            anchor: None,
            opener: if open {
                Opener::Initial
            } else {
                Opener::Imperative
            },
            intent: Intent::new(options),
            life: Lifecycle::new(open),
            presentation: options.preset.presentation(options.presentation, false),
            small_touch: false,
            pending: None,
            latest: None,
            single_trigger: None,
            gone_at_open: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn latest(&self) -> bool {
        self.latest.unwrap_or_else(|| self.is_open())
    }

    pub fn active(&self) -> Option<&K> {
        self.popup.active()
    }

    pub fn payload(&self) -> Option<&P> {
        self.payload.as_ref()
    }

    pub fn anchor(&self) -> Option<Rect> {
        self.anchor
    }

    pub fn opener(&self) -> Opener {
        if let Some(Pending::Open(_, by)) = self.pending {
            return by;
        }
        self.opener
    }

    pub fn presentation(&self) -> Presentation {
        self.presentation
    }

    pub fn set_viewport(&mut self, width: f32, coarse: bool) {
        self.small_touch = coarse && width <= 640.0;
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.options.disabled = disabled;
        if disabled {
            self.intent.cancel_open();
        }
    }

    pub fn set_dismissible(&mut self, dismissible: bool) {
        self.options.dismissible = dismissible;
    }

    pub fn is_dismissible(&self) -> bool {
        self.options.dismissible
    }

    pub fn policy(&self) -> LayerPolicy {
        let preset = self.options.preset;
        let modal = self
            .options
            .modal
            .unwrap_or_else(|| preset.modal(self.presentation));
        let mut policy = preset.policy(modal);
        policy.tab = self.options.tab.unwrap_or(policy.tab);
        policy.blur = self.options.blur.unwrap_or(policy.blur);
        policy.outside = self.options.outside.unwrap_or(policy.outside);
        policy
    }

    pub fn position(&self) -> Option<Position> {
        if self.presentation == Presentation::Sheet {
            return None;
        }
        self.options.preset.position()
    }

    pub fn place(
        &self,
        fallback: Rect,
        size: crate::Point,
        viewport: Rect,
        position: Option<Position>,
    ) -> Option<Placement> {
        let defaults = self.position()?;
        Some(
            position
                .unwrap_or(defaults)
                .place(self.anchor.unwrap_or(fallback), size, viewport),
        )
    }

    pub fn wake_at(&self) -> Option<Ms> {
        [self.life.wake_at(), self.intent.wake_at()]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn on(&mut self, input: Input<K, P, R>, now: Ms) -> Vec<Effect<K, P, R>> {
        self.on_with(input, now, |_| true)
    }

    pub fn on_with(
        &mut self,
        input: Input<K, P, R>,
        now: Ms,
        mut accept: impl FnMut(&Request<K, P, R>) -> bool,
    ) -> Vec<Effect<K, P, R>> {
        if self.life.destroyed() {
            return Vec::new();
        }
        let mut step = Step {
            now,
            accept: &mut accept,
            effects: Vec::new(),
        };
        match input {
            Input::Open(request) => self.show(request, None, &mut step),
            Input::Close(request) => self.hide(request, &mut step),
            Input::SetOpen(open, reason) => self.set_open(open, reason, &mut step),
            Input::Toggle(reason) => self.set_open(!self.latest(), reason, &mut step),
            Input::Sync(open) => self.sync(open, &mut step),
            Input::EndTick => self.latest = None,
            Input::Abort(session) => {
                if self.session() == Some(session) {
                    self.hide(Close::default(), &mut step);
                }
            }
            Input::Focus => {
                if let Some(key) = self.trigger() {
                    step.effects.push(Effect::FocusTrigger(key.clone()));
                }
            }
            Input::Interact(event) => self.interact(event, &mut step),
            Input::Modal(modal) => {
                let before = self.policy();
                self.options.modal = modal;
                if self.showing() && before != self.policy() {
                    step.effects.push(Effect::Layer(self.policy()));
                }
            }
            Input::Bind => self.bind(&mut step),
            Input::Unbind => self.unbind(&mut step),
            Input::Finished(animation, part) => self.finish(animation, part, &mut step),
            Input::Wake => {
                self.wake_motion(&mut step);
                self.wake_intent(&mut step);
            }
            Input::Destroy => self.destroy(&mut step),
        }
        step.effects
    }

    fn set_open(&mut self, open: bool, reason: Reason, step: &mut Step<'_, K, P, R>) {
        if open && self.latest() {
            return;
        }
        if open {
            self.show(Open::default(), Some(reason), step);
        } else {
            self.hide(Close::new(reason, Source::Programmatic), step);
        }
    }

    fn change_payload(
        &mut self,
        payload: Option<P>,
        reason: Reason,
        source: Source,
        step: &mut Step<'_, K, P, R>,
    ) -> bool {
        if payload == self.payload {
            return false;
        }
        if !step.ask(Request::Payload {
            trigger: self.active().cloned(),
            payload: payload.clone(),
            reason,
            source,
        }) {
            return false;
        }
        self.payload = payload;
        true
    }

    fn show(
        &mut self,
        request: Open<K, P>,
        open_reason: Option<Reason>,
        step: &mut Step<'_, K, P, R>,
    ) {
        if request.aborted {
            step.effects
                .push(Effect::Unopened(Reason::Imperative, Source::Programmatic));
            return;
        }
        self.intent.cancel_open();
        let reason = open_reason.unwrap_or(request.reason);
        let source = request.source;
        let reopening = self.latest();
        let replacing = request.trigger.is_some() && request.trigger.as_ref() != self.active();
        if reopening && request.by != Opener::Hover {
            if self.opener == Opener::Hover {
                self.opener = request.by;
            }
            if let Some(Pending::Open(_, by)) = &mut self.pending
                && *by == Opener::Hover
            {
                *by = request.by;
            }
        }
        if reopening && request.trigger.is_some() && !replacing {
            return;
        }
        let supplied = request.payload != Payload::Omitted;
        let payload = match request.payload {
            Payload::Set(value) => Some(value),
            Payload::Clear | Payload::Omitted => None,
        };
        let before = self.popup.clone();
        let previous = self.payload.clone();
        if let Some(trigger) = request.trigger {
            self.select_trigger(trigger);
        }
        let changed = (!reopening || replacing || supplied)
            && self.change_payload(payload, request.reason, source, step);
        if reopening {
            if replacing || (changed && request.anchor.is_some()) {
                self.anchor = request.anchor;
                if self.showing() && self.position().is_some() {
                    step.effects.push(Effect::Reposition);
                }
            }
            return;
        }
        if !step.ask(Request::Open {
            trigger: self.active().cloned(),
            payload: self.payload.clone(),
            reason,
            source,
        }) {
            self.popup = before;
            if changed {
                self.change_payload(previous.clone(), request.reason, source, step);
                self.payload = previous;
            }
            step.effects.push(Effect::Unopened(reason, source));
            return;
        }
        self.anchor = request.anchor;
        self.life.begin_session();
        self.request(Pending::Open(reason, request.by), step);
    }

    fn hide(&mut self, close: Close<R>, step: &mut Step<'_, K, P, R>) {
        if !self.latest() {
            self.intent.cancel_open();
            return;
        }
        if let Some(refusal) = close.cause.refusal(self.options.dismissible) {
            if refusal == Refusal::Attempt {
                step.effects
                    .push(Effect::DismissAttempt(close.cause, close.source));
            }
            return;
        }
        if step.ask(Request::Close(close.clone())) {
            self.request(Pending::Close(close), step);
        }
    }

    fn request(&mut self, change: Pending<R>, step: &mut Step<'_, K, P, R>) {
        let open = matches!(change, Pending::Open(..));
        self.pending = Some(change);
        if self.options.open.is_some() {
            self.latest = Some(open);
        } else {
            self.sync(open, step);
        }
    }

    fn sync(&mut self, open: bool, step: &mut Step<'_, K, P, R>) {
        self.latest = None;
        let pending = self.pending.take();
        if open == self.is_open() {
            if !open && self.session().is_some() {
                let close = match pending {
                    Some(Pending::Close(close)) => close,
                    Some(Pending::Open(..)) | None => Close::default(),
                };
                self.settle(close, step);
            }
            return;
        }
        if open {
            let (reason, by) = match pending {
                Some(Pending::Open(reason, by)) => (reason, by),
                Some(Pending::Close(_)) | None => (Reason::Imperative, Opener::Imperative),
            };
            self.start_open(reason, by, step);
        } else {
            let close = match pending {
                Some(Pending::Close(close)) => close,
                Some(Pending::Open(..)) | None => Close::default(),
            };
            self.start_close(close, step);
        }
    }
}

#[cfg(test)]
mod tests;
