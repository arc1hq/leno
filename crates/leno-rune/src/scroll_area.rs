//! Scroll bars over a viewport. Keep one [`ScrollArea`] in app state, wrap the
//! content with [`ScrollArea::viewport`], and draw a [`ScrollArea::bar`] with a
//! [`ScrollArea::thumb`] inside it for each axis that overflows. Bars follow the
//! viewport without rebuilding the view.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leno::pattern::scroll_area::Bar;
use rune::{Anim, Direction, Drag, El, Live, Phase, ScrollPos, ScrollSource, ScrollSpec, Tx, col};

/// How long bars stay after the last scroll.
const HOLD: Duration = Duration::from_millis(800);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

impl Axis {
    fn has(self, side: Side) -> bool {
        match self {
            Axis::Vertical => side == Side::Vertical,
            Axis::Horizontal => side == Side::Horizontal,
            Axis::Both => true,
        }
    }
}

/// The axis that one bar moves along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Vertical,
    Horizontal,
}

impl Side {
    fn of(self, [x, y]: [f32; 2]) -> f32 {
        match self {
            Side::Vertical => y,
            Side::Horizontal => x,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Side::Vertical => "y",
            Side::Horizontal => "x",
        }
    }
}

/// Sizes across and along a bar. `bar` takes the pointer and `thumb` is drawn,
/// `inset` from the edge and from both ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sizes {
    pub bar: f32,
    pub thumb: f32,
    pub inset: f32,
    pub least: f32,
}

#[derive(Debug, Default)]
struct Shared {
    axis: Cell<Axis>,
    sizes: Cell<Sizes>,
    at: Cell<ScrollPos>,
    view: Cell<[f32; 2]>,
    /// The top of the viewport in the window.
    top: Cell<f32>,
    content: Cell<[f32; 2]>,
    /// The content in the window, which scrolling moves.
    origin: Cell<[f32; 2]>,
    inside: Cell<bool>,
    held: Cell<Option<Side>>,
}

/// Where one viewport stands. Clones share the same viewport.
#[derive(Clone, Debug)]
pub struct ScrollArea {
    shared: Rc<Shared>,
    vertical: Live<[f32; 4]>,
    horizontal: Live<[f32; 4]>,
    shown: Live<f32>,
    shift: Live<[f32; 2]>,
}

impl Default for ScrollArea {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollArea {
    pub fn new() -> Self {
        Self {
            shared: Rc::default(),
            vertical: Live::new([0.0; 4]),
            horizontal: Live::new([0.0; 4]),
            shown: Live::new(0.0),
            shift: Live::new([0.0; 2]),
        }
    }

    /// Points scrolled from the start of each axis, `[x, y]`.
    pub fn offset(&self) -> [f32; 2] {
        self.shared.at.get().offset
    }

    /// Whether the content is longer than the viewport along a scrolling axis.
    pub fn overflows(&self, side: Side) -> bool {
        self.shared.axis.get().has(side) && self.reach(side) > 0.0
    }

    /// The size of the viewport, `[width, height]`.
    pub(crate) fn view(&self) -> [f32; 2] {
        self.shared.view.get()
    }

    /// The content in the window, `[x, y, width, height]`.
    pub(crate) fn content(&self) -> [f32; 4] {
        let ([x, y], [w, h]) = (self.shared.origin.get(), self.shared.content.get());
        [x, y, w, h]
    }

    /// The bottom of the viewport in the window, once it is laid out.
    pub(crate) fn bottom(&self) -> Option<f32> {
        let [_, height] = self.view();
        (height > 0.0).then(|| self.shared.top.get() + height)
    }

    /// How far the content can scroll along an axis.
    pub(crate) fn reach(&self, side: Side) -> f32 {
        Bar::new(
            side.of(self.shared.view.get()),
            side.of(self.shared.content.get()),
        )
        .reach()
    }

    /// Whether the pointer holds this bar's thumb.
    pub fn held(&self, side: Side) -> bool {
        self.shared.held.get() == Some(side)
    }

    /// Follow the pointer over the area that holds the viewport and its bars.
    pub fn area(&self, element: El) -> El {
        let area = self.clone();
        element.on_hover_change_any(move |inside, tx| {
            tx.live_only();
            area.shared.inside.set(inside);
            area.reveal(false);
        })
    }

    /// Scroll `content` inside `element`, which needs a bounded size. It takes a
    /// Tab stop only while the content overflows. `key` must be unique in the window.
    pub fn viewport(&self, element: El, key: &str, axis: Axis, content: El) -> El {
        self.shared.axis.set(axis);
        let element = match axis {
            Axis::Vertical => element.scroll(ScrollSpec::default()),
            Axis::Horizontal => element.scroll_x(),
            Axis::Both => element.scroll_xy(),
        };
        let (moved, viewed, filled) = (self.clone(), self.clone(), self.clone());
        let content = col()
            .key(format!("{key}-content"))
            .child(content)
            .on_layout_any(move |[x, y, w, h], tx| {
                filled.shared.origin.set([x, y]);
                filled.measure(tx, |shared| shared.content.set([w, h]));
            });
        let content = if axis == Axis::Vertical {
            content.w_full()
        } else {
            content
        };
        element
            .key(key)
            .focusable(self.overflows(Side::Vertical) || self.overflows(Side::Horizontal))
            .on_layout_any(move |[_, y, w, h], tx| {
                viewed.shared.top.set(y);
                viewed.measure(tx, |shared| shared.view.set([w, h]));
            })
            .on_scroll_offset(move |at| moved.follow(at))
            .child(content)
    }

    /// Bind the strip along one edge. A press beside the thumb scrolls by a page
    /// and the thumb drags. `fade` moves the bar in and out of view.
    pub fn bar(&self, element: El, viewport: &str, side: Side, fade: impl Into<Anim>) -> El {
        let (bar, target) = (self.clone(), viewport.to_owned());
        element
            .key(format!("{viewport}-bar-{}", side.name()))
            .a11y_hidden()
            .live_opacity(self.shown.smooth_with(fade))
            .wheel_scrolls(viewport)
            .on_drag_any(move |drag, tx| bar.drag(side, &target, drag, tx))
    }

    /// Place the thumb inside its bar.
    pub fn thumb(&self, element: El, side: Side) -> El {
        element.absolute(0.0, 0.0).live_rect(self.live(side))
    }

    /// Set the sizes that place each thumb. Call this whenever you build the bars.
    pub fn resize(&self, sizes: Sizes) {
        if self.shared.sizes.replace(sizes) != sizes {
            self.place();
        }
    }

    fn live(&self, side: Side) -> &Live<[f32; 4]> {
        match side {
            Side::Vertical => &self.vertical,
            Side::Horizontal => &self.horizontal,
        }
    }

    /// Record a size, and rebuild the view only when a bar appears or leaves.
    fn measure(&self, tx: &mut Tx, record: impl FnOnce(&Shared)) {
        let overflow = || [Side::Vertical, Side::Horizontal].map(|side| self.overflows(side));
        let before = overflow();
        record(&self.shared);
        if before == overflow() {
            tx.live_only();
        }
        self.place();
    }

    /// Move an element outside the viewport sideways with the content, such as
    /// a row of headings above it. Clip it to the width of the viewport.
    pub fn beside(&self, element: El) -> El {
        element.live_offset(&self.shift)
    }

    fn follow(&self, at: ScrollPos) {
        self.shared.at.set(at);
        let [x, _] = at.offset;
        self.shift.set([if self.rtl() { x } else { -x }, 0.0]);
        self.place();
        if at.source != ScrollSource::None {
            self.reveal(true);
        }
    }

    fn reveal(&self, scrolled: bool) {
        if self.shared.inside.get() || self.shared.held.get().is_some() {
            self.shown.set(1.0);
        } else if scrolled {
            self.shown.pulse(1.0, 0.0, HOLD);
        } else {
            self.shown.set(0.0);
        }
    }

    pub(crate) fn rtl(&self) -> bool {
        self.shared.at.get().direction == Direction::Rtl
    }

    fn geometry(&self, side: Side) -> Bar {
        let sizes = self.shared.sizes.get();
        let view = side.of(self.shared.view.get());
        Bar::new(view, side.of(self.shared.content.get()))
            .track(self.length(side) - 2.0 * sizes.inset)
            .least(sizes.least)
    }

    fn length(&self, side: Side) -> f32 {
        side.of(self.shared.view.get()) - self.corner()
    }

    /// Room to leave at the end of each bar while both show.
    pub fn corner(&self) -> f32 {
        if self.overflows(Side::Vertical) && self.overflows(Side::Horizontal) {
            self.shared.sizes.get().bar
        } else {
            0.0
        }
    }

    fn place(&self) {
        let Sizes {
            bar, thumb, inset, ..
        } = self.shared.sizes.get();
        for side in [Side::Vertical, Side::Horizontal] {
            let placed = self.geometry(side).thumb(side.of(self.offset()));
            let rect = placed.map_or([0.0; 4], |at| {
                let start = inset + at.start;
                match side {
                    Side::Vertical if self.rtl() => [inset, start, thumb, at.length],
                    Side::Vertical => [bar - inset - thumb, start, thumb, at.length],
                    Side::Horizontal if self.rtl() => {
                        let start = self.length(side) - start - at.length;
                        [start, bar - inset - thumb, at.length, thumb]
                    }
                    Side::Horizontal => [start, bar - inset - thumb, at.length, thumb],
                }
            });
            self.live(side).set(rect);
        }
    }

    fn drag(&self, side: Side, viewport: &str, drag: &mut Drag, tx: &mut Tx) {
        let bar = self.geometry(side);
        let mirrored = side == Side::Horizontal && self.rtl();
        let (at, moved) = match side {
            Side::Vertical => (drag.y, drag.dy),
            Side::Horizontal if mirrored => (drag.w - drag.x, -drag.dx),
            Side::Horizontal => (drag.x, drag.dx),
        };
        let offset = side.of(self.offset());
        match drag.phase {
            Phase::Down => {
                let at = at - self.shared.sizes.get().inset;
                let grabbed = bar
                    .thumb(offset)
                    .is_some_and(|thumb| (thumb.start..=thumb.start + thumb.length).contains(&at));
                if grabbed {
                    drag.data = offset;
                    self.shared.held.set(Some(side));
                } else {
                    tx.live_only();
                    scroll(viewport, side, bar.page(offset, at), tx);
                }
            }
            Phase::Move => {
                tx.live_only();
                if self.held(side) {
                    scroll(viewport, side, bar.drag(drag.data, moved), tx);
                }
            }
            Phase::Up => {
                if !self.held(side) {
                    tx.live_only();
                    return;
                }
                if drag.cancelled() {
                    scroll(viewport, side, drag.data, tx);
                }
                self.shared.held.set(None);
                self.reveal(false);
            }
        }
    }
}

fn scroll(viewport: &str, side: Side, to: f32, tx: &mut Tx) {
    match side {
        Side::Vertical => tx.scroll_to_y(viewport, to),
        Side::Horizontal => tx.scroll_to_x(viewport, to),
    }
}
