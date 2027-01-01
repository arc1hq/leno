//! A dialog at an edge of the window that a pointer can drag away.

mod snaps;
mod take;

pub use leno::Side;
use leno::behavior::popup_controller::Preset;
use leno::behavior::swipe::{self, Release, Swipe};
use leno::{Ms, Reason};
use rune::{Drag, El, Live, Phase, Transition, Tx, memo};
pub use snaps::{SnapPoint, Snaps};

use crate::overlay;
use crate::popup::Popup;

/// An open or closed drawer and the drag that moves it.
#[derive(Clone, Debug)]
pub struct Drawer {
    popup: Popup,
    swipe: Option<Swipe>,
    offset: Live<[f32; 2]>,
    shade: Live<f32>,
    rest: snaps::Rest,
}

/// A closed drawer. `id` is the panel's key.
pub fn new(id: impl Into<String>) -> Drawer {
    Drawer::new(id)
}

impl Drawer {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            popup: Popup::new(id, Preset::Dialog, None),
            swipe: None,
            offset: Live::new([0.0, 0.0]),
            shade: Live::new(1.0),
            rest: snaps::Rest::new(),
        }
    }

    /// The dialog behind the drawer, for its title, description and labels.
    pub fn popup(&self) -> &Popup {
        &self.popup
    }

    pub fn id(&self) -> &str {
        self.popup.id()
    }

    /// The key that takes focus when the drawer opens.
    #[must_use]
    pub fn initial_focus(mut self, target: impl Into<String>) -> Self {
        self.popup = self.popup.initial_focus(target);
        self
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn reason(&self) -> Reason {
        self.popup.reason()
    }

    /// Whether a drag is moving the drawer.
    pub fn dragging(&self) -> bool {
        self.swipe.as_ref().is_some_and(Swipe::taking) || self.rest.dragging()
    }

    /// Keep the drawer open on Escape, a press outside and a drag.
    pub fn set_dismissible(&mut self, enabled: bool) {
        self.popup.set_dismissible(enabled);
    }

    pub fn open(&mut self, tx: &mut Tx) {
        let was_open = self.is_open();
        self.popup.open(tx);
        if !was_open && self.is_open() {
            self.opened(tx);
        }
    }

    pub fn close(&mut self, reason: Reason, tx: &mut Tx) {
        self.hand_over_focus(tx);
        self.popup.close(reason, tx);
    }

    fn opened(&mut self, tx: &mut Tx) {
        self.settle();
        self.popup.keep_focus(false);
        self.begin_rest(tx);
    }

    /// How far a drag has moved the panel from its edge. It stays where a
    /// drag let go while the panel leaves.
    pub fn offset(&self) -> Live<[f32; 2]> {
        self.offset.clone()
    }

    /// How much of the scrim a drag leaves, from 1 at rest to 0.
    pub fn shade(&self) -> Live<f32> {
        self.shade.clone()
    }

    fn settle(&mut self) {
        self.swipe = None;
        self.offset.set([0.0, 0.0]);
        self.shade.set(1.0);
    }

    pub fn trigger<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let opened = bind.clone();
        self.popup
            .trigger(element, move |s| &mut bind(s).popup)
            .chain_on_press(move |s: &mut S, tx: &mut Tx| {
                let drawer = opened(s);
                if drawer.is_open() {
                    drawer.opened(tx);
                }
            })
    }

    pub fn close_button<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + 'static,
    ) -> El {
        self.popup
            .close_button(element, move |s| &mut bind(s).popup)
    }

    /// Let a drag on this part of the panel move it toward `side`.
    pub fn grab<S: 'static>(
        &self,
        element: El,
        side: Side,
        bind: impl Fn(&mut S) -> &mut Self + 'static,
    ) -> El {
        if self.rest.active() {
            return self.haul_by(element, false, bind);
        }
        let [w, h] = memo::layout_size(self.id()).unwrap_or_default();
        let extent = match side {
            Side::Top | Side::Bottom => h,
            Side::Left | Side::Right => w,
        };
        element.on_drag(move |s: &mut S, drag: &mut Drag, tx| {
            if !bind(s).drag(side, extent, drag, tx) {
                tx.live_only();
            }
        })
    }

    fn drag(&mut self, side: Side, extent: f32, drag: &Drag, tx: &mut Tx) -> bool {
        let now = Ms::secs(tx.clock());
        let input = match drag.phase {
            Phase::Down => {
                self.swipe = Some(Swipe::new(&[side.into()]).extent(extent));
                swipe::Input::Down { now }
            }
            Phase::Move => swipe::Input::Move {
                dx: drag.dx,
                dy: drag.dy,
                now,
            },
            Phase::Up if drag.cancelled() => swipe::Input::Cancel,
            Phase::Up => swipe::Input::Up { now },
        };
        let Some(swipe) = self.swipe.as_mut() else {
            return false;
        };
        let Some(release) = swipe.on(input) else {
            if swipe.taking() {
                self.offset.snap(swipe.offset());
                self.shade.snap(1.0 - swipe.progress());
            }
            return false;
        };
        self.swipe = None;
        if matches!(release, Release::Dismissed(..)) {
            self.close(Reason::Swipe, tx);
        }
        if self.is_open() {
            self.settle();
        }
        !self.is_open()
    }

    /// Place the panel at `side`, with `room` clear before the opposite edge
    /// of a drawer at the top or bottom. With [`Snaps`], they decide both.
    pub fn surface<S: 'static>(
        &self,
        element: El,
        (side, room): (Side, f32),
        transition: Transition,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        if self.rest.active() {
            return self.sized_surface(element, transition, bind);
        }
        let panel = self
            .popup
            .modal(element, move |s| &mut bind(s).popup)
            .instant_changes()
            .transition(transition);
        let edge = |at: Side| (side != at).then_some(0.0);
        let layer = self.popup.layer(Some(transition));
        let layer = match side {
            Side::Bottom => layer
                .justify_end()
                .pt(room)
                .child(panel.w_full().max_h_full()),
            Side::Top => layer.pb(room).child(panel.w_full().max_h_full()),
            Side::Left | Side::Right => layer.child(
                panel
                    .pin(edge(Side::Right), Some(0.0), edge(Side::Left), Some(0.0))
                    .unmirrored(),
            ),
        };
        overlay::moving(self.id(), layer, transition)
    }

    pub fn backdrop(&self, element: El, transition: Transition) -> El {
        self.popup.backdrop_with_transition(element, transition)
    }
}
