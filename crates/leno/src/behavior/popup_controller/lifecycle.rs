// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::behavior::focus::Initial;
use crate::behavior::presence::{self, Presence, Timing};
use crate::{Change, Ms, Reason};

use super::{
    Cause, Close, Effect, FocusLocation, Opener, PopupController, Preset, ReturnMode, Source, Step,
    Tab,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session(u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub enter: Ms,
    pub exit: Ms,
    pub backdrop_exit: Ms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationPart {
    Content,
    Backdrop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animation {
    id: u64,
    pub entering: bool,
    pub content_until: Option<Ms>,
    pub backdrop_until: Option<Ms>,
}

impl Animation {
    fn until(self) -> Option<Ms> {
        self.content_until.max(self.backdrop_until)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Binding {
    Ready,
    Waiting,
    Attached,
    Destroyed,
}

#[derive(Clone, Debug)]
pub(super) struct Lifecycle {
    presence: Presence,
    session: Option<Session>,
    serial: u64,
    binding: Binding,
    animation: Option<Animation>,
    finished: [bool; 2],
    waiting_enter: bool,
    closed_by_press: bool,
}

impl Lifecycle {
    pub(super) fn new(open: bool) -> Self {
        let mut presence = Presence::new(Timing::default());
        if open {
            presence.on(presence::Input::ShowNow, Ms::ZERO);
        }
        Self {
            presence,
            session: open.then_some(Session(1)),
            serial: 1,
            binding: Binding::Ready,
            animation: None,
            finished: [false; 2],
            waiting_enter: false,
            closed_by_press: false,
        }
    }

    pub(super) fn begin_session(&mut self) {
        if self.session.is_none() {
            self.serial = self.serial.wrapping_add(1);
            self.session = Some(Session(self.serial));
        }
    }

    pub(super) fn destroyed(&self) -> bool {
        self.binding == Binding::Destroyed
    }

    pub(super) fn wake_at(&self) -> Option<Ms> {
        let animation = self.animation?;
        [animation.content_until, animation.backdrop_until]
            .into_iter()
            .zip(self.finished)
            .filter_map(|(time, done)| if done { None } else { time })
            .max()
    }
}

impl<K: Clone + PartialEq, P: Clone + PartialEq, R: Clone> PopupController<K, P, R> {
    pub fn mounted(&self) -> bool {
        self.life.presence.mounted()
    }

    pub fn showing(&self) -> bool {
        self.is_open() && self.life.binding == Binding::Attached
    }

    pub fn exiting(&self) -> bool {
        self.life.presence.leaving()
    }

    pub fn shields_backdrop(&self) -> bool {
        self.exiting() && self.life.closed_by_press && self.policy().modal.consume_outside
    }

    pub fn session(&self) -> Option<Session> {
        self.life.session
    }

    pub fn animation(&self) -> Option<Animation> {
        self.life.animation
    }

    pub(super) fn start_open(&mut self, reason: Reason, by: Opener, step: &mut Step<'_, K, P, R>) {
        self.cancel_animation(step);
        self.life.begin_session();
        self.life.presence.on(presence::Input::ShowNow, step.now);
        self.life.waiting_enter = true;
        self.life.closed_by_press = false;
        self.opener = by;
        self.intent.cancel_open();
        self.single_trigger = Some(self.intent.count() <= 1);
        self.gone_at_open = self
            .active()
            .filter(|key| !self.intent.contains(key))
            .cloned();
        self.popup.apply(Change {
            open: true,
            reason,
            trigger: None,
            switch: false,
            instant: false,
        });
        self.presentation = self
            .options
            .preset
            .presentation(self.options.presentation, self.small_touch);
        step.effects.push(Effect::Changed(true));
        if self.life.binding != Binding::Waiting {
            self.bind(step);
        }
    }

    pub(super) fn bind(&mut self, step: &mut Step<'_, K, P, R>) {
        if self.life.binding == Binding::Attached || self.exiting() {
            return;
        }
        if !self.is_open() {
            self.life.binding = Binding::Ready;
            return;
        }
        let first = self.life.waiting_enter || self.life.binding == Binding::Ready;
        self.life.binding = Binding::Attached;
        if self.opener == Opener::Initial && first {
            self.presentation = self
                .options
                .preset
                .presentation(self.options.presentation, self.small_touch);
        }
        let policy = self.policy();
        step.effects.push(Effect::Layer(policy));
        if self.position().is_some() {
            step.effects.push(Effect::Reposition);
        }
        let recover = policy.tab == Tab::Trap && self.intent.focus != FocusLocation::Content;
        if first || recover {
            let initial = self.opener.initial(self.options.preset, true);
            let initial = if initial == Initial::Stay {
                initial
            } else {
                self.options.initial_focus.unwrap_or(initial)
            };
            if initial != Initial::Stay && self.intent.focus != FocusLocation::Content {
                self.intent.focus = FocusLocation::Content;
                step.effects.push(Effect::InitialFocus(initial));
            }
        }
        if self.life.waiting_enter {
            self.life.waiting_enter = false;
            self.animate(true, step);
        }
    }

    pub(super) fn unbind(&mut self, step: &mut Step<'_, K, P, R>) {
        if self.showing() {
            step.effects.push(Effect::ReleaseLayer);
            if self.intent.focus == FocusLocation::Content {
                self.intent.focus = FocusLocation::Lost;
            }
        }
        self.life.binding = Binding::Waiting;
        if self.life.animation.is_some() {
            self.cancel_animation(step);
            if self.exiting() {
                self.complete(false, step);
            } else {
                self.life.waiting_enter = true;
            }
        }
    }

    pub(super) fn settle(&mut self, close: Close<R>, step: &mut Step<'_, K, P, R>) {
        if let Some(session) = self.life.session.take() {
            step.effects.push(Effect::Settled(session, close));
        }
    }

    pub(super) fn start_close(&mut self, close: Close<R>, step: &mut Step<'_, K, P, R>) {
        let shown = self.showing();
        self.cancel_animation(step);
        self.life.waiting_enter = false;
        self.life.closed_by_press = close.cause == Cause::Popup(Reason::OutsidePress);
        self.popup.close(close.cause.reason());
        let mode = close.focus.unwrap_or(self.options.return_focus);
        self.settle(close, step);
        step.effects.push(Effect::Changed(false));
        if shown {
            self.life.binding = Binding::Ready;
            step.effects.push(Effect::ReleaseLayer);
            if mode != ReturnMode::None
                && self.options.preset != Preset::Tooltip
                && matches!(
                    self.intent.focus,
                    FocusLocation::Content | FocusLocation::Lost
                )
            {
                step.effects
                    .push(Effect::ReturnFocus(mode, self.return_targets()));
            }
        }
        self.opener = Opener::Imperative;
        self.intent.reset();
        let motion = self.options.motion;
        let exit = if shown {
            motion.exit.max(motion.backdrop_exit)
        } else {
            Ms::ZERO
        };
        self.life.presence.retime(Timing {
            exit,
            ..Timing::default()
        });
        self.life.presence.on(presence::Input::Hide, step.now);
        if shown {
            self.animate(false, step);
        } else {
            self.complete(false, step);
        }
    }

    fn animate(&mut self, entering: bool, step: &mut Step<'_, K, P, R>) {
        let motion = self.options.motion;
        let until = |delay: Ms| (delay > Ms::ZERO).then(|| step.now.after(delay));
        self.life.serial = self.life.serial.wrapping_add(1);
        let animation = Animation {
            id: self.life.serial,
            entering,
            content_until: until(if entering { motion.enter } else { motion.exit }),
            backdrop_until: if entering {
                None
            } else {
                until(motion.backdrop_exit)
            },
        };
        if animation.until().is_none() {
            self.complete(entering, step);
            return;
        }
        self.life.finished = [
            animation.content_until.is_none(),
            animation.backdrop_until.is_none(),
        ];
        self.life.animation = Some(animation);
        step.effects.push(Effect::Animate(animation));
    }

    fn cancel_animation(&mut self, step: &mut Step<'_, K, P, R>) {
        if let Some(old) = self.life.animation.take() {
            step.effects.push(Effect::Cancel(old));
        }
    }

    pub(super) fn finish(
        &mut self,
        animation: Animation,
        part: AnimationPart,
        step: &mut Step<'_, K, P, R>,
    ) {
        if self.life.animation != Some(animation) {
            return;
        }
        self.life.finished[usize::from(part == AnimationPart::Backdrop)] = true;
        self.wake_motion(step);
    }

    pub(super) fn wake_motion(&mut self, step: &mut Step<'_, K, P, R>) {
        if let Some(animation) = self.life.animation
            && self.life.wake_at().is_none_or(|at| at <= step.now)
        {
            self.life.animation = None;
            self.complete(animation.entering, step);
        }
    }

    fn complete(&mut self, open: bool, step: &mut Step<'_, K, P, R>) {
        if !open && let Some(until) = self.life.presence.wake_at() {
            self.life.presence.on(presence::Input::Wake, until);
        }
        step.effects.push(Effect::Complete(open));
    }

    pub(super) fn destroy(&mut self, step: &mut Step<'_, K, P, R>) {
        self.cancel_animation(step);
        if self.showing() {
            step.effects.push(Effect::ReleaseLayer);
        }
        self.settle(Close::new(Cause::Unmount, Source::Programmatic), step);
        self.popup.close(Reason::Imperative);
        self.intent.reset();
        self.pending = None;
        self.latest = None;
        self.life.presence = Presence::new(Timing::default());
        self.life.binding = Binding::Destroyed;
    }
}
