//! Lets a finger that scrolled the content to its end go on with the drawer.

use std::cell::Cell;
use std::rc::Rc;

use leno::Side;
use rune::{
    ArenaDecision, ArenaEvent, ArenaMember, ArenaPointerEvent, ArenaPointerKind, ArenaResolution,
    ContactTracker, GesturePhase, RecognizerOutput, ScrollPos, ScrollSource,
};

/// A pull this far past the end cannot be rounding.
const PAST: f32 = 0.5;

/// Where the content is scrolled to, and whether a finger does it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Body {
    offset: [f32; 2],
    most: [f32; 2],
    direct: bool,
}

impl From<ScrollPos> for Body {
    fn from(at: ScrollPos) -> Self {
        Self {
            offset: at.offset,
            most: at.max,
            direct: at.source == ScrollSource::Direct,
        }
    }
}

impl Body {
    /// Whether the finger pulls toward the edge at `side` past what can scroll,
    /// or any way along that axis if nothing can.
    fn pulled(self, side: Side) -> bool {
        let axis = match side {
            Side::Left | Side::Right => 0,
            Side::Top | Side::Bottom => 1,
        };
        let (offset, most) = (self.offset[axis], self.most[axis]);
        let (before, after) = (offset < -PAST, offset > most + PAST);
        self.direct
            && match side {
                _ if most <= PAST => before || after,
                Side::Bottom | Side::Right => before,
                Side::Top | Side::Left => after,
            }
    }
}

/// Waits until a finger pulls the content past its end, and then takes it.
pub(super) struct Take {
    side: Side,
    body: Rc<Cell<Body>>,
    last: Option<ArenaPointerEvent>,
    from: Option<(f32, f32)>,
}

impl Take {
    pub fn new(side: Side, body: Rc<Cell<Body>>) -> Self {
        Self {
            side,
            body,
            last: None,
            from: None,
        }
    }

    fn pan(&self, phase: GesturePhase, cancelled: bool) -> Option<RecognizerOutput> {
        let (from, at) = (self.from?, self.last?);
        let before = at.pos;
        Some(RecognizerOutput::Pan {
            phase,
            pos: before,
            dx: 0.0,
            dy: 0.0,
            total_dx: before.0 - from.0,
            total_dy: before.1 - from.1,
            time: at.time,
            cancelled,
        })
    }
}

impl ArenaMember for Take {
    fn name(&self) -> &'static str {
        "drawer"
    }

    fn on_event(
        &mut self,
        event: &ArenaEvent,
        contacts: &ContactTracker,
        out: &mut Vec<RecognizerOutput>,
    ) -> ArenaDecision {
        let ArenaEvent::Pointer(event) = event else {
            return ArenaDecision::Pending;
        };
        if self.from.is_some() {
            if self
                .last
                .is_some_and(|last| last.contact_id != event.contact_id)
            {
                return ArenaDecision::Pending;
            }
            self.last = Some(*event);
            let (phase, cancelled) = match event.kind {
                ArenaPointerKind::Down | ArenaPointerKind::Move => (GesturePhase::Moved, false),
                ArenaPointerKind::Up => (GesturePhase::Ended, false),
                ArenaPointerKind::Cancel => (GesturePhase::Ended, true),
            };
            out.extend(self.pan(phase, cancelled));
            if phase == GesturePhase::Ended {
                self.from = None;
            }
            return ArenaDecision::Pending;
        }
        self.last = Some(*event);
        match event.kind {
            ArenaPointerKind::Down if event.touch && contacts.len() <= 1 => ArenaDecision::Pending,
            ArenaPointerKind::Move if self.body.get().pulled(self.side) => ArenaDecision::Accept,
            ArenaPointerKind::Move => ArenaDecision::Pending,
            ArenaPointerKind::Down | ArenaPointerKind::Up | ArenaPointerKind::Cancel => {
                ArenaDecision::Reject
            }
        }
    }

    fn on_resolve(&mut self, resolution: ArenaResolution, out: &mut Vec<RecognizerOutput>) {
        match resolution {
            ArenaResolution::Accepted => {
                self.from = self.last.map(|last| last.pos);
                out.extend(self.pan(GesturePhase::Began, false));
            }
            ArenaResolution::Rejected => {}
            ArenaResolution::Cancelled => {
                out.extend(self.pan(GesturePhase::Ended, true));
                self.from = None;
            }
        }
    }

    fn reset(&mut self) {
        self.last = None;
        self.from = None;
    }
}
