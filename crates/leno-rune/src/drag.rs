//! What a list and a tree share while people move their rows.

use leno::behavior::auto_scroll::{AutoScroll, Inset, Scroller};
use leno::behavior::drag::{THRESHOLD, threshold};
use leno::behavior::reorder::{Key, KeyEvent};
use rune::{Direction, Drag, El, LiveRegion, Phase, PointerKind, Tx};

use crate::scroll_area::{ScrollArea, Side};

/// A row under a pressed pointer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Press {
    pub key: String,
    /// The held point, from the top left of the row.
    pub at: [f32; 2],
    /// How far the content was scrolled when the press began, and is now.
    from: [f32; 2],
    pub scrolled: [f32; 2],
    by: [f32; 2],
    /// Whether the press became a drag.
    pub live: bool,
}

impl Press {
    pub fn new(key: String, at: [f32; 2], area: &ScrollArea, live: bool) -> Self {
        let from = area.offset();
        Self {
            key,
            at,
            from,
            scrolled: from,
            by: [0.0; 2],
            live,
        }
    }

    /// Take the travel of the pointer. Returns whether the press becomes a drag now.
    pub fn follow(&mut self, by: [f32; 2], area: &ScrollArea) -> bool {
        self.by = by;
        self.scrolled = area.offset();
        let starts = !self.live && threshold([0.0; 2], by, THRESHOLD);
        self.live |= starts;
        starts
    }

    /// How far the pointer went over the content since the press. From right to left, a view
    /// counts what it scrolled from the right.
    pub fn travel(&self, rtl: bool) -> [f32; 2] {
        let [x, y] = [0, 1].map(|axis| self.scrolled[axis] - self.from[axis]);
        [self.by[0] + if rtl { -x } else { x }, self.by[1] + y]
    }
}

/// What a pointer did to a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Touch {
    pub phase: Phase,
    pub by: [f32; 2],
    /// Where the press began in the element that drags, and where the pointer is in the window.
    pub at: [f32; 2],
    pub window: [f32; 2],
    pub cancelled: bool,
    /// A held finger drags at once.
    pub held: bool,
    pub rtl: bool,
}

impl Touch {
    fn new(drag: &Drag, held: bool) -> Self {
        Self {
            phase: drag.phase,
            by: [drag.dx, drag.dy],
            at: [drag.start_x, drag.start_y],
            window: drag.window_point(),
            cancelled: drag.cancelled(),
            held,
            rtl: drag.direction() == Direction::Rtl,
        }
    }
}

/// Let a pointer drag by all of a handle.
pub(crate) fn handle<S: 'static>(
    element: El,
    send: impl Fn(&mut S, Touch, &mut Tx) + 'static,
) -> El {
    element
        .touch_drags_at_once()
        .on_drag(move |s: &mut S, drag, tx| send(s, Touch::new(drag, false), tx))
}

/// Let a mouse drag a whole row. A finger scrolls from there, and drags once it has rested.
pub(crate) fn whole<S: 'static>(
    element: El,
    sideways: bool,
    send: impl Fn(&mut S, Touch, &mut Tx) + Clone + 'static,
) -> El {
    let rest = send.clone();
    element
        .touch_drag_axis(!sideways)
        .on_drag(move |s: &mut S, drag, tx| {
            if drag.touch() {
                tx.live_only();
            } else {
                send(s, Touch::new(drag, false), tx);
            }
        })
        .long_press_pointer_kinds([PointerKind::Touch])
        .on_long_press_drag(move |s: &mut S, drag, tx| rest(s, Touch::new(drag, true), tx))
}

/// Scrolls while a drag is held near an edge.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pull {
    scroll: AutoScroll<()>,
    at: f64,
}

/// The length of the frame that [`AutoScroll`] steps by.
const FRAME: f64 = 1.0 / 60.0;

impl Pull {
    pub fn stop(&mut self) {
        self.scroll.stop();
    }

    /// `at` is the pointer in the content, along `side`. Returns where the content goes.
    pub fn step(&mut self, area: &ScrollArea, side: Side, at: f32, tx: &mut Tx) -> Option<f32> {
        let now = tx.clock();
        let passed = if tx.drag_repeat() {
            now - self.at
        } else {
            FRAME
        };
        self.at = now;
        #[expect(clippy::cast_possible_truncation, reason = "a few frames")]
        let frames = (passed / FRAME).clamp(0.0, 3.0) as f32;
        let (view, offset) = match side {
            Side::Vertical => (area.view()[1], area.offset()[1]),
            Side::Horizontal => (area.view()[0], area.offset()[0]),
        };
        let reach = area.reach(side);
        if reach <= 0.0 {
            return None;
        }
        // Across the content the pointer may be anywhere, so this only looks along it.
        self.scroll.update([0.5, at - offset]);
        let steps = self.scroll.tick(
            Some(&()),
            &[Scroller {
                key: (),
                parent: None,
                bounds: [0.0, 0.0, 1.0, view],
                inset: Inset::default(),
                offset: [0.0, offset],
                limit: [0.0, reach],
            }],
        );
        let by = steps.first()?.by[1] * frames;
        tx.drag_repeat_next_frame();
        Some((offset + by).clamp(0.0, reach))
    }
}

/// `None` leaves the key to the elements around the rows.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated Rune keys to the host"
)]
pub(crate) fn key(event: &rune::KeyEvent, tx: &Tx) -> Option<KeyEvent> {
    let key = match &event.key {
        rune::Key::Text(text) if text == " " => Key::Space,
        rune::Key::Enter => Key::Enter,
        rune::Key::Up => Key::Up,
        rune::Key::Down => Key::Down,
        rune::Key::Left => Key::Left,
        rune::Key::Right => Key::Right,
        rune::Key::Home => Key::Home,
        rune::Key::End => Key::End,
        rune::Key::Escape => Key::Escape,
        rune::Key::Tab => Key::Tab,
        _ => return None,
    };
    let mods = event.mods;
    Some(KeyEvent {
        modified: mods.cmd || mods.ctrl || mods.logo || mods.alt || mods.shift,
        rtl: tx.key_direction() == Direction::Rtl,
        ..key.into()
    })
}

pub(crate) fn say(words: String, tx: &mut Tx) {
    tx.announce(words, LiveRegion::Assertive);
}

/// Item keys may hold slashes, which separate keys in a Rune path.
pub(crate) fn escaped(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}
