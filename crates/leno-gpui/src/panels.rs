//! Window-local popup controllers. Store one [`Popup`] per trigger in the view,
//! then bind a fresh trigger and surface on each render. IDs must be stable.

mod focus;
mod layout;
mod slide;
mod snaps;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    Anchor, App, Bounds, ClickEvent, FocusHandle, Pixels, SharedString, Subscription, Window, px,
};
use leno::{
    Modal, Ms, Reason,
    behavior::popup_controller::{
        Close, Effect, Input, Interaction, Options, PopupController, Preset, Request, Source,
        Trigger,
    },
};

use crate::fade::Fade;

pub(crate) use layout::{MARGIN, room};
pub use layout::{Surface, attached};
pub use leno::behavior::snap_points::SnapPoint;
pub use snaps::Snaps;

struct State {
    id: SharedString,
    kind: Preset,
    controller: RefCell<PopupController<()>>,
    reason: Cell<Reason>,
    trigger: FocusHandle,
    scope: FocusHandle,
    cancel: FocusHandle,
    initial: RefCell<Option<FocusHandle>>,
    previous: RefCell<Option<FocusHandle>>,
    focus_guard: RefCell<Option<Subscription>>,
    bounds: Cell<Bounds<Pixels>>,
    placement: Cell<(Anchor, Pixels)>,
    fade: Fade,
    slide: slide::Slide,
    rest: snaps::Rest,
    priority: Cell<usize>,
}

/// A clonable handle to one trigger and one popup in the same window.
#[derive(Clone)]
pub struct Popup(Rc<State>);

impl Popup {
    /// A nonmodal surface centered below the trigger.
    pub fn popover(id: impl Into<SharedString>, cx: &App) -> Self {
        Self::new(id.into(), Preset::Popover, cx)
    }

    /// A modal surface dismissible by a click on its backdrop.
    pub fn dialog(id: impl Into<SharedString>, cx: &App) -> Self {
        Self::new(id.into(), Preset::Dialog, cx)
    }

    /// A modal prompt that ignores outside presses.
    pub fn alert_dialog(id: impl Into<SharedString>, cx: &App) -> Self {
        Self::new(id.into(), Preset::AlertDialog, cx)
    }

    fn new(id: SharedString, kind: Preset, cx: &App) -> Self {
        let mut controller = PopupController::new(Options {
            preset: kind,
            modal: kind.dialog().then_some(Modal::On.into()),
            ..Options::default()
        });
        controller.register(Trigger {
            key: (),
            payload: None,
            disabled: false,
        });
        Self(Rc::new(State {
            id,
            kind,
            controller: RefCell::new(controller),
            reason: Cell::new(Reason::None),
            trigger: cx.focus_handle().tab_stop(true),
            scope: cx.focus_handle(),
            cancel: cx.focus_handle().tab_stop(true),
            initial: RefCell::default(),
            previous: RefCell::default(),
            focus_guard: RefCell::default(),
            bounds: Cell::default(),
            placement: Cell::new((Anchor::BottomCenter, px(4.))),
            fade: Fade::default(),
            slide: slide::Slide::default(),
            rest: snaps::Rest::new(cx),
            priority: Cell::new(1),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    pub fn is_open(&self) -> bool {
        self.0.controller.borrow().is_open()
    }

    pub fn is_modal(&self) -> bool {
        self.0.kind.dialog()
    }

    pub fn is_alert(&self) -> bool {
        self.0.kind == Preset::AlertDialog
    }

    pub fn reason(&self) -> Reason {
        self.0.reason.get()
    }

    /// Dismissal via Escape, focus loss or an outside press.
    pub fn set_dismissible(&self, enabled: bool) {
        self.0.controller.borrow_mut().set_dismissible(enabled);
    }

    /// Select a trigger edge for nonmodal placement.
    pub fn set_placement(&self, edge: Anchor, gap: Pixels) {
        self.0.placement.set((edge, gap));
    }

    pub fn trigger_focus(&self) -> &FocusHandle {
        &self.0.trigger
    }

    /// Focus a custom child on open. Reset to `None` to focus the surface.
    pub fn set_initial_focus(&self, target: Option<FocusHandle>) {
        self.0.initial.replace(target);
    }

    /// Whether a custom initial focus target has already been configured.
    pub fn has_initial_focus(&self) -> bool {
        self.0.initial.borrow().is_some()
    }

    /// Track this handle on the dismiss action for a safe initial focus target.
    pub fn close_focus(&self) -> &FocusHandle {
        &self.0.cancel
    }

    pub fn open(&self, window: &mut Window, cx: &mut App) {
        self.send(Input::SetOpen(true, Reason::Imperative), window, cx);
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.send(Input::Close(Close::default()), window, cx);
    }

    /// Dismiss from a button. Returns true only when an open panel closed.
    pub fn dismiss(&self, event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
        if !self.is_top(window, cx) {
            return false;
        }
        self.send(
            Input::Close(Close::new(Reason::ClosePress, source(event))),
            window,
            cx,
        );
        !self.is_open()
    }

    fn interact(&self, interaction: Interaction<()>, window: &mut Window, cx: &mut App) {
        self.send(Input::Interact(interaction), window, cx);
    }

    fn send(&self, input: Input<()>, window: &mut Window, cx: &mut App) {
        let effects = self.0.controller.borrow_mut().on(input, Ms::ZERO);
        for effect in effects {
            match effect {
                Effect::Requested(Request::Open { reason, .. }) => self.0.reason.set(reason),
                Effect::Settled(_, close) => self.0.reason.set(close.cause.reason()),
                Effect::Changed(open) => {
                    self.0.fade.start(cx);
                    if open {
                        self.0.rest.open();
                        self.push(window, cx);
                    } else {
                        self.0.slide.close(cx);
                        self.0.rest.close(cx);
                        self.pop(window, cx);
                    }
                    window.refresh();
                }
                Effect::InitialFocus(_) => self.focus_initial(window, cx),
                Effect::ReturnFocus(..) => self.restore_focus(window, cx),
                Effect::Requested(_)
                | Effect::DismissAttempt(..)
                | Effect::Unopened(..)
                | Effect::Complete(_)
                | Effect::Layer(_)
                | Effect::ReleaseLayer
                | Effect::FocusTrigger(())
                | Effect::Tab(_)
                | Effect::Reposition
                | Effect::Animate(_)
                | Effect::Cancel(_) => {}
            }
        }
    }
}

impl gpui::Focusable for Popup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.trigger_focus().clone()
    }
}

fn source(event: &ClickEvent) -> Source {
    match event {
        ClickEvent::Keyboard(_) => Source::Keyboard,
        ClickEvent::Mouse(_) => Source::Mouse,
        ClickEvent::Touch(_) => Source::Touch,
    }
}
