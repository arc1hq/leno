use leno::behavior::swipe::{self, Release, Swipe};
use leno::pattern::toast::{Direction, Input, Reason};
use rune::{Drag, El, GesturePhase, Phase, Tx, WheelEvent};

use super::{Toasts, now};

/// What a swipe input did to its toast.
#[derive(Clone, Copy, Default)]
struct Swiped {
    closed: bool,
    taken: bool,
}

pub(super) fn bind<S: 'static>(
    card: El,
    id: &str,
    directions: &[Direction],
    bind: impl Fn(&mut S) -> &mut Toasts + Clone + 'static,
) -> El {
    let across: Vec<Direction> = directions
        .iter()
        .copied()
        .filter(|d| matches!(d, Direction::Left | Direction::Right))
        .collect();
    let wheeled = (bind.clone(), id.to_owned());
    let (id, directions) = (id.to_owned(), directions.to_vec());
    card.on_drag(move |s: &mut S, drag: &mut Drag, tx| {
        if !bind(s).drag(&id, &directions, drag, tx) {
            tx.live_only();
        }
    })
    .on_wheel(move |s: &mut S, event: WheelEvent, tx| {
        let (bind, id) = &wheeled;
        let swiped = bind(s).wheel(id, &across, &event, tx);
        if !swiped.closed {
            tx.live_only();
        }
        swiped.taken || swiped.closed
    })
}

impl Toasts {
    fn drag(&mut self, id: &str, directions: &[Direction], drag: &Drag, tx: &mut Tx) -> bool {
        let now = now(tx);
        let input = match drag.phase {
            Phase::Down => {
                self.start(id, directions);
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
        self.swiped(id, input, tx).closed
    }

    fn start(&mut self, id: &str, directions: &[Direction]) {
        if let Some((left, _)) = self.swipe.replace((id.to_owned(), Swipe::new(directions)))
            && left != id
        {
            self.offset(&left).set([0.0, 0.0]);
        }
    }

    /// Follow a trackpad's fingers. A notched wheel and coasting do nothing.
    fn wheel(&mut self, id: &str, across: &[Direction], event: &WheelEvent, tx: &mut Tx) -> Swiped {
        if !event.precise || event.momentum {
            return Swiped::default();
        }
        let phase = match event.phase {
            GesturePhase::Began => {
                // A held pointer keeps its swipe.
                if self.swipe.as_ref().is_none_or(|(on, _)| on != id) {
                    self.start(id, across);
                }
                swipe::Wheel::Began
            }
            GesturePhase::Moved => swipe::Wheel::Moved,
            GesturePhase::Ended if event.cancelled => {
                return self.swiped(id, swipe::Input::Cancel, tx);
            }
            GesturePhase::Ended => swipe::Wheel::Ended,
        };
        let input = swipe::Input::Wheel {
            dx: event.dx,
            dy: event.dy,
            phase,
            now: now(tx),
        };
        self.swiped(id, input, tx)
    }

    /// Release a trackpad swipe whose end never arrived.
    pub(super) fn wake_swipe(&mut self, tx: &mut Tx) -> bool {
        let Some(id) = self.swipe.as_ref().map(|(id, _)| id.clone()) else {
            return false;
        };
        let now = now(tx);
        self.swiped(&id, swipe::Input::Wake { now }, tx).closed
    }

    fn swiped(&mut self, id: &str, input: swipe::Input, tx: &mut Tx) -> Swiped {
        let offset = self.offset(id);
        let Some((_, swipe)) = self.swipe.as_mut().filter(|(on, _)| on == id) else {
            return Swiped::default();
        };
        let took = swipe.taking();
        let release = swipe.on(input);
        let taken = took || swipe.taking();
        let Some(release) = release else {
            if swipe.taking() {
                offset.snap(swipe.offset());
            }
            if let Some(due) = swipe.wake_at() {
                tx.wake_at(due.as_secs());
            }
            return Swiped {
                closed: false,
                taken,
            };
        };
        self.swipe = None;
        let closed = match release {
            Release::Back => {
                offset.set([0.0, 0.0]);
                false
            }
            Release::Dismissed(direction, _) => {
                self.send(Input::Close(id.to_owned(), Reason::Swipe(direction)), tx);
                true
            }
        };
        Swiped { closed, taken }
    }
}
