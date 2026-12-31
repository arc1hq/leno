// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::behavior::focus::Initial;
use crate::behavior::hover::{self, Hover, Part, Seen};
use crate::{Change, Ms, Point, Popup, Reason, Rect};

use super::geometry::Bridge;
use super::{
    Blur, Cause, Close, Effect, Open, Opener, Options, OutsidePress, Payload, PopupController,
    Preset, ReturnMode, ReturnTargets, Source, Step, TabAction, TabStop, outside_focus,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger<K, P> {
    pub key: K,
    pub payload: Option<P>,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusLocation {
    Trigger,
    Content,
    #[default]
    Outside,
    Lost,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Interaction<K> {
    Press(K, Source),
    Enter {
        key: K,
        source: Source,
        warm: bool,
    },
    EnterContent,
    Leave(Part, Point),
    Move(Point),
    FocusTrigger(K, Source),
    Focus(FocusLocation),
    Tab {
        from: TabStop,
        count: usize,
        backwards: bool,
    },
    Escape,
    Back,
    Outside(OutsidePress),
    WindowBlur {
        external_frame: bool,
    },
    AnchorVisible(bool),
}

#[derive(Clone, Debug)]
pub(super) struct Intent<K, P> {
    triggers: Vec<Trigger<K, P>>,
    hover: Hover,
    delays: hover::Delays,
    hovered: Option<(K, Source)>,
    focus_at: Option<(K, Ms)>,
    bridge: Option<Bridge>,
    crossing: Option<Part>,
    pub(super) focus: FocusLocation,
    hidden: bool,
}

impl<K: PartialEq, P> Intent<K, P> {
    pub(super) fn new(options: Options) -> Self {
        let delays = options.hover.unwrap_or_else(|| options.preset.delays());
        Self {
            triggers: Vec::new(),
            hover: Hover::new(delays),
            delays,
            hovered: None,
            focus_at: None,
            bridge: None,
            crossing: None,
            focus: FocusLocation::Outside,
            hidden: false,
        }
    }

    pub(super) fn count(&self) -> usize {
        self.triggers.len()
    }

    pub(super) fn contains(&self, key: &K) -> bool {
        self.triggers.iter().any(|trigger| &trigger.key == key)
    }

    pub(super) fn wake_at(&self) -> Option<Ms> {
        [
            self.hover.wake_at(),
            self.focus_at.as_ref().map(|(_, at)| *at),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(super) fn cancel_open(&mut self) {
        self.hover = Hover::new(self.delays);
        self.focus_at = None;
        self.crossing = None;
    }

    fn cancel_trigger(&mut self, key: &K) {
        if self.hovered.as_ref().is_some_and(|(k, _)| k == key) {
            self.hovered = None;
            self.hover.closed();
            self.crossing = None;
        }
        if self.focus_at.as_ref().is_some_and(|(k, _)| k == key) {
            self.focus_at = None;
        }
    }

    pub(super) fn reset(&mut self) {
        self.cancel_open();
        self.hovered = None;
        self.focus = FocusLocation::Outside;
        self.hidden = false;
        self.bridge = None;
    }
}

impl<K: Clone + PartialEq, P: Clone + PartialEq, R: Clone> PopupController<K, P, R> {
    pub fn register(&mut self, trigger: Trigger<K, P>) {
        if trigger.disabled && !self.latest() {
            self.intent.cancel_trigger(&trigger.key);
        }
        if self.active().is_none() {
            self.select_trigger(trigger.key.clone());
        }
        if let Some(old) = self
            .intent
            .triggers
            .iter_mut()
            .find(|old| old.key == trigger.key)
        {
            *old = trigger;
        } else {
            self.intent.triggers.push(trigger);
        }
    }

    pub fn unregister(&mut self, key: &K) {
        self.intent.triggers.retain(|trigger| &trigger.key != key);
        self.intent.cancel_trigger(key);
        if self.active() == Some(key) && !self.latest() && !self.is_open() {
            self.popup = Popup::closed();
            if let Some(first) = self.intent.triggers.first() {
                self.select_trigger(first.key.clone());
            }
        }
    }

    pub fn trigger(&self) -> Option<&K> {
        self.active()
            .filter(|key| self.intent.contains(key))
            .or_else(|| self.intent.triggers.first().map(|trigger| &trigger.key))
    }

    pub fn return_targets(&self) -> ReturnTargets<K> {
        let only = self
            .single_trigger
            .unwrap_or_else(|| self.intent.count() <= 1);
        let trigger = if only || self.active() == self.gone_at_open.as_ref() {
            self.trigger()
        } else {
            self.active().filter(|key| self.intent.contains(key))
        };
        ReturnTargets {
            trigger: trigger.cloned(),
            fallback: self.trigger().cloned(),
            previous_first: matches!(self.opener, Opener::Imperative | Opener::Initial),
        }
    }

    pub fn expanded(&self, key: &K) -> bool {
        self.is_open() && self.active().is_none_or(|active| active == key)
    }

    pub fn controls(&self, key: &K) -> bool {
        self.mounted() && self.active().is_none_or(|active| active == key)
    }

    pub fn set_bridge(&mut self, trigger: Rect, popup: Rect) {
        self.intent.bridge = Some(Bridge::new(trigger, popup, 4.0));
    }

    pub fn tracking_pointer(&self) -> bool {
        self.intent.crossing.is_some()
    }

    pub(super) fn select_trigger(&mut self, key: K) {
        self.popup.apply(Change {
            open: self.is_open(),
            reason: self.popup.reason(),
            trigger: Some(key),
            switch: self.is_open(),
            instant: self.popup.instant(),
        });
    }

    fn enabled(&self, key: &K) -> Option<&Trigger<K, P>> {
        self.intent
            .triggers
            .iter()
            .find(|trigger| &trigger.key == key && !trigger.disabled && !self.options.disabled)
    }

    fn open_trigger(
        &mut self,
        key: K,
        reason: Reason,
        source: Source,
        step: &mut Step<'_, K, P, R>,
    ) {
        let Some(trigger) = self.enabled(&key) else {
            return;
        };
        let by = if reason == Reason::TriggerHover {
            Opener::Hover
        } else {
            source.into()
        };
        let payload = trigger.payload.clone().map_or(Payload::Clear, Payload::Set);
        self.show(
            Open {
                trigger: Some(key),
                payload,
                reason,
                source,
                by,
                ..Open::default()
            },
            None,
            step,
        );
    }

    fn press(&mut self, key: K, source: Source, step: &mut Step<'_, K, P, R>) {
        if self.enabled(&key).is_none() {
            return;
        }
        self.intent.cancel_open();
        let same = self.active().is_none_or(|active| active == &key);
        if self.options.preset.passive() {
            if self.latest() {
                self.hide(
                    Close::new(
                        if same {
                            Reason::TriggerPress
                        } else {
                            Reason::OutsidePress
                        },
                        source,
                    ),
                    step,
                );
            }
            return;
        }
        if !self.options.preset.press() {
            return;
        }
        if self.latest() && same && self.opener() != Opener::Hover {
            self.hide(Close::new(Reason::TriggerPress, source), step);
        } else {
            self.open_trigger(key, Reason::TriggerPress, source, step);
        }
    }

    fn hover(&mut self, event: hover::Input, warm: bool, step: &mut Step<'_, K, P, R>) {
        let seen = Seen {
            open: self.is_open(),
            reason: if self.opener == Opener::Hover {
                Reason::TriggerHover
            } else {
                Reason::None
            },
            instant: warm,
            ..Seen::default()
        };
        for effect in self.intent.hover.on(event, step.now, seen) {
            let Some((key, source)) = self.intent.hovered.clone() else {
                continue;
            };
            match effect {
                hover::Effect::Open => self.open_trigger(key, Reason::TriggerHover, source, step),
                hover::Effect::Close => {
                    if self.intent.focus != FocusLocation::Content {
                        self.leave(Reason::TriggerHover.into(), source, step);
                    }
                }
            }
        }
    }

    fn leave(&mut self, cause: Cause, source: Source, step: &mut Step<'_, K, P, R>) {
        self.hide(
            Close {
                focus: Some(ReturnMode::None),
                ..Close::new(cause, source)
            },
            step,
        );
    }

    fn enter_trigger(&mut self, key: K, source: Source, warm: bool, step: &mut Step<'_, K, P, R>) {
        if (!self.options.preset.passive() && self.options.hover.is_none())
            || source == Source::Touch
            || self.enabled(&key).is_none()
        {
            return;
        }
        self.intent.hover = Hover::new(self.intent.delays);
        self.intent.crossing = None;
        self.intent.hovered = Some((key, source));
        self.hover(hover::Input::Enter(Part::Trigger), warm, step);
    }

    fn over_bridge(&self, at: Point) -> bool {
        self.intent
            .bridge
            .as_ref()
            .is_some_and(|bridge| bridge.contains(at))
    }

    pub(super) fn wake_intent(&mut self, step: &mut Step<'_, K, P, R>) {
        if let Some((key, at)) = self.intent.focus_at.clone()
            && at <= step.now
        {
            self.intent.focus_at = None;
            self.open_trigger(key, Reason::TriggerFocus, Source::Keyboard, step);
        }
        self.hover(hover::Input::Wake, false, step);
    }

    fn focus_trigger(&mut self, key: K, source: Source, step: &mut Step<'_, K, P, R>) {
        self.intent.focus = FocusLocation::Trigger;
        self.intent.focus_at = None;
        if !self.options.preset.passive()
            || source != Source::Keyboard
            || self.enabled(&key).is_none()
        {
            return;
        }
        let delay = self.intent.delays.open;
        if self.is_open() || self.options.preset == Preset::Tooltip || delay == Ms::ZERO {
            self.open_trigger(key, Reason::TriggerFocus, source, step);
        } else {
            self.intent.focus_at = Some((key, step.now.after(delay)));
        }
    }

    fn focused(&mut self, location: FocusLocation, step: &mut Step<'_, K, P, R>) {
        let old = self.intent.focus;
        self.intent.focus = location;
        self.intent.focus_at = None;
        if !self.showing() {
            return;
        }
        if location == FocusLocation::Lost
            && old == FocusLocation::Content
            && self.options.preset != Preset::Tooltip
        {
            step.effects.push(Effect::InitialFocus(Initial::Popup));
        } else if location == FocusLocation::Outside
            && (self.policy().dismiss_on_focus_loss()
                || (self.options.preset.passive() && self.opener != Opener::Hover))
        {
            self.leave(Reason::FocusOut.into(), Source::Keyboard, step);
        }
    }

    pub(super) fn interact(&mut self, event: Interaction<K>, step: &mut Step<'_, K, P, R>) {
        match event {
            Interaction::Press(key, source) => self.press(key, source, step),
            Interaction::Enter { key, source, warm } => self.enter_trigger(key, source, warm, step),
            Interaction::EnterContent => {
                let crossed = self.intent.crossing.take();
                self.hover(hover::Input::Enter(Part::Popup), false, step);
                if crossed == Some(Part::Trigger) {
                    self.hover(hover::Input::Leave(Part::Trigger), false, step);
                }
            }
            Interaction::Leave(part, at) => {
                if self.is_open() && self.opener == Opener::Hover && self.over_bridge(at) {
                    self.intent.crossing = Some(part);
                } else {
                    self.hover(hover::Input::Leave(part), false, step);
                }
            }
            Interaction::Move(at) => {
                if let Some(part) = self.intent.crossing
                    && !self.over_bridge(at)
                {
                    self.intent.crossing = None;
                    self.hover(hover::Input::Leave(part), false, step);
                }
            }
            Interaction::FocusTrigger(key, source) => self.focus_trigger(key, source, step),
            Interaction::Focus(location) => self.focused(location, step),
            Interaction::Escape => self.hide(Close::new(Reason::EscapeKey, Source::Keyboard), step),
            Interaction::Back => {
                if self.policy().takes_back() {
                    self.hide(Close::new(Cause::Back, Source::Programmatic), step);
                }
            }
            Interaction::Outside(press) => {
                let mode = outside_focus(
                    press.phase,
                    press.focusable,
                    self.policy().modal.consume_outside,
                );
                self.hide(
                    Close {
                        focus: Some(mode),
                        ..Close::new(Reason::OutsidePress, press.source)
                    },
                    step,
                );
            }
            Interaction::WindowBlur { external_frame } => {
                let cause = match self.policy().blur {
                    Blur::Always => Cause::WindowBlur,
                    Blur::ExternalFrame if external_frame => Reason::FocusOut.into(),
                    Blur::ExternalFrame | Blur::Never => return,
                };
                self.leave(cause, Source::Programmatic, step);
            }
            Interaction::AnchorVisible(visible) => {
                if !self.showing() || self.position().is_none() {
                    return;
                }
                let hidden = self.intent.hidden;
                self.intent.hidden = !visible;
                if !visible && !hidden {
                    self.hide(Close::new(Cause::AnchorHidden, Source::Programmatic), step);
                }
            }
            Interaction::Tab {
                from,
                count,
                backwards,
            } => {
                if !self.showing()
                    || (from == TabStop::Trigger && count == 0 && self.options.preset.passive())
                {
                    return;
                }
                match self.policy().tab.action(from, count, backwards) {
                    TabAction::Native => {}
                    TabAction::Close => self.leave(Reason::FocusOut.into(), Source::Keyboard, step),
                    action @ (TabAction::Focus(_) | TabAction::AfterTrigger) => {
                        step.effects.push(Effect::Tab(action));
                    }
                }
            }
        }
    }
}
