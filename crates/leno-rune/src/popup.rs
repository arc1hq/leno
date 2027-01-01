mod surface;
#[cfg(test)]
mod tests;

use leno::behavior::hover::{Delays, Part};
use leno::behavior::popup_controller::{
    Close, Effect, FocusLocation, Input, Interaction, Options, PopupController, Preset, Source,
    Trigger,
};
use leno::{Modal, Ms, Reason};
use rune::{Align, El, HasPopup, Side, Transition, Tx};

#[derive(Clone, Debug)]
pub struct Popup {
    id: String,
    trigger: String,
    /// What the surface hangs from, if not the trigger.
    anchor: Option<String>,
    initial: Option<String>,
    transition: Option<Transition>,
    controller: PopupController<()>,
    preset: Preset,
    hover: bool,
    side: Side,
    align: Align,
    gap: f32,
    top: Option<f32>,
    reason: Reason,
    /// Leave focus where it is when this closes.
    keeps_focus: bool,
    /// Takes focus back in place of the trigger.
    back: Option<String>,
}

impl Popup {
    pub(crate) fn new(id: impl Into<String>, preset: Preset, hover: Option<Delays>) -> Self {
        let id = id.into();
        let mut controller = PopupController::new(Options {
            preset,
            hover,
            modal: preset.dialog().then_some(Modal::On.into()),
            ..Options::default()
        });
        controller.register(Trigger {
            key: (),
            payload: None,
            disabled: false,
        });
        Self {
            trigger: format!("{id}-trigger"),
            anchor: None,
            id,
            initial: None,
            transition: None,
            controller,
            preset,
            hover: hover.is_some(),
            side: Side::Bottom,
            align: Align::Center,
            gap: 6.0,
            top: None,
            reason: Reason::None,
            keeps_focus: false,
            back: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn trigger_id(&self) -> &str {
        &self.trigger
    }

    pub fn is_open(&self) -> bool {
        self.controller.is_open()
    }

    pub fn reason(&self) -> Reason {
        self.reason
    }

    #[must_use]
    pub fn transition(mut self, transition: Transition) -> Self {
        self.transition = Some(transition);
        self
    }

    #[must_use]
    pub fn initial_focus(mut self, target: impl Into<String>) -> Self {
        self.initial = Some(target.into());
        self
    }

    /// Key the trigger differently than `{id}-trigger`.
    #[must_use]
    pub fn triggered_by(mut self, key: impl Into<String>) -> Self {
        self.trigger = key.into();
        self
    }

    /// Hang the surface from a larger element around the trigger, such as a field.
    /// Presses on it do not dismiss the surface.
    #[must_use]
    pub fn anchored_to(mut self, key: impl Into<String>) -> Self {
        self.anchor = Some(key.into());
        self
    }

    #[must_use]
    pub fn placement(mut self, side: Side, align: Align, gap: f32) -> Self {
        self.side = side;
        self.align = align;
        self.gap = gap;
        self
    }

    /// Hang a dialog from this share of the window's height instead of centering it.
    #[must_use]
    pub fn top(mut self, share: f32) -> Self {
        self.top = Some(share);
        self
    }

    /// Give focus to this element once the surface closes, or to the trigger again. Use
    /// it when a key opens the surface from somewhere else.
    pub fn return_focus_to(&mut self, key: Option<String>) {
        self.back = key;
    }

    pub fn set_dismissible(&mut self, enabled: bool) {
        self.controller.set_dismissible(enabled);
    }

    pub(crate) fn is_dismissible(&self) -> bool {
        self.controller.is_dismissible()
    }

    pub(crate) fn focuses(&self, key: &str) -> bool {
        self.initial.as_deref() == Some(key)
    }

    pub(crate) fn keep_focus(&mut self, keep: bool) {
        self.keeps_focus = keep;
    }

    pub(crate) fn escape(&mut self, tx: &mut Tx) {
        self.interact(Interaction::Escape, tx);
    }

    pub fn open(&mut self, tx: &mut Tx) {
        self.send(Input::SetOpen(true, Reason::Imperative), tx);
    }

    pub fn close(&mut self, reason: Reason, tx: &mut Tx) {
        self.send(Input::Close(Close::new(reason, source(tx))), tx);
    }

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        if self
            .controller
            .wake_at()
            .is_none_or(|due| due > Ms::secs(tx.clock()))
        {
            return false;
        }
        let before = self.is_open();
        self.send(Input::Wake, tx);
        before != self.is_open()
    }

    fn interact(&mut self, event: Interaction<()>, tx: &mut Tx) {
        self.send(Input::Interact(event), tx);
    }

    fn send(&mut self, event: Input<()>, tx: &mut Tx) {
        let now = Ms::secs(tx.clock());
        for effect in self.controller.on(event, now) {
            match effect {
                Effect::Requested(leno::behavior::popup_controller::Request::Open {
                    reason,
                    ..
                }) => {
                    self.reason = reason;
                }
                Effect::Settled(_, close) => {
                    self.reason = close.cause.reason();
                }
                Effect::InitialFocus(_) => {
                    if let Some(target) = &self.initial {
                        tx.focus_when_shown(target, tx.by_keys());
                    } else if !self.preset.dialog() {
                        tx.focus_when_shown(&self.id, tx.by_keys());
                    }
                }
                Effect::ReturnFocus(..)
                    if !self.keeps_focus
                        && !matches!(self.reason, Reason::OutsidePress | Reason::FocusOut) =>
                {
                    let to = self.back.as_ref().unwrap_or(&self.trigger);
                    tx.return_focus(to, tx.by_keys());
                }
                Effect::Changed(_)
                | Effect::Layer(_)
                | Effect::ReleaseLayer
                | Effect::ReturnFocus(..)
                | Effect::Requested(_)
                | Effect::FocusTrigger(())
                | Effect::DismissAttempt(..)
                | Effect::Unopened(..)
                | Effect::Complete(_)
                | Effect::Tab(_)
                | Effect::Reposition
                | Effect::Animate(_)
                | Effect::Cancel(_) => {}
            }
        }
        if let Some(due) = self.controller.wake_at() {
            tx.wake_at(due.as_secs());
        }
    }

    pub fn trigger<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let mut element = element.key(&self.trigger);
        if self.hover {
            let hover = bind.clone();
            element = element.chain_on_hover_change_handler(rune::BoolHandler::new(
                move |s: &mut S, inside, tx| {
                    let event = if inside {
                        Interaction::Enter {
                            key: (),
                            source: Source::Mouse,
                            warm: false,
                        }
                    } else {
                        Interaction::Leave(Part::Trigger, [0.0; 2])
                    };
                    hover(s).interact(event, tx);
                },
            ));
        }
        if self.is_open() {
            element = element.controls(&self.id);
            if !self.preset.dialog() {
                let focus = bind.clone();
                element = element.chain_on_focus_within_change(move |s: &mut S, inside, tx| {
                    if !inside {
                        let popup = focus(s);
                        if popup.is_open() && !tx.focus_within(&popup.id) {
                            popup.interact(Interaction::Focus(FocusLocation::Outside), tx);
                        }
                    }
                });
            }
        }
        element
            .role("button")
            .press_on_return()
            .focusable(true)
            .has_popup(HasPopup::Dialog)
            .expanded(self.is_open())
            .chain_on_press(move |s: &mut S, tx: &mut Tx| {
                if !tx.key_repeat() {
                    bind(s).interact(Interaction::Press((), source(tx)), tx);
                }
            })
    }

    pub fn close_button<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + 'static,
    ) -> El {
        element
            .key(format!("{}-close", self.id))
            .role("button")
            .press_on_return()
            .focusable(true)
            .chain_on_press(move |s: &mut S, tx: &mut Tx| {
                bind(s).close(Reason::ClosePress, tx);
            })
    }
}

fn source(tx: &Tx) -> Source {
    if tx.by_keys() {
        Source::Keyboard
    } else {
        Source::Mouse
    }
}
