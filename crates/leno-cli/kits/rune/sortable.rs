// SPDX-License-Identifier: MIT-0

//! Items that people put in order by dragging or with the keyboard.

use super::icons;
use super::popup::{RING, elevated};
use super::scroll_area::bars;
use super::style::{Part, Theme, disable_if, restyle, spring, text_style};
use super::theme::{DISABLED, FOCUS, MOTION, SHADOW, SPACE, TYPE};
use leno_rune::{reorder::List, scroll_area::Axis};
use rune::{El, Spring, Transition, Tx, col, icon, row};

pub use leno_rune::reorder::{Change, Event, Item, Model, Orientation, Place, Row, sort_to};

/// A list with one Tab stop. Space picks up an item, and the arrow keys move it.
///
/// It fills the width and shows every item. In a parent with a set height it scrolls instead,
/// also while an item is dragged to an edge.
#[must_use]
pub struct Sortable<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    orientation: Orientation,
    group: &'a [String],
    handle: bool,
    disabled: bool,
    row_style: Option<Part<'a>>,
}

impl<'a> Sortable<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            orientation: Orientation::Vertical,
            group: &[],
            handle: true,
            disabled: false,
            row_style: None,
        }
    }

    /// Lay the items out in a row, or in a grid that wraps. Give the items of a grid a width
    /// with [`style_row`](Self::style_row).
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Move these items together when one of them is picked up, such as the selected ones.
    pub fn group(mut self, keys: &'a [String]) -> Self {
        self.group = keys;
        self
    }

    /// Without a handle the whole item drags. A finger on it scrolls, and drags once it has
    /// rested.
    pub fn handle(mut self, handle: bool) -> Self {
        self.handle = handle;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every item.
    pub fn style_row(mut self, style: Part<'a>) -> Self {
        self.row_style = Some(style);
        self
    }

    /// `content` fills an item beside its handle. Pass every event to [`Model::on`], and apply
    /// the [`Change`] that it returns to your own data, such as with [`sort_to`].
    pub fn build<S: 'static>(
        self,
        items: &[Item],
        model: &Model,
        content: impl Fn(&Row<'_>) -> El,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let mut list = List::new(self.key, items);
        list.orientation = self.orientation;
        list.group = self.group.into();
        list.disabled = self.disabled;
        let rows = list.rows(model);
        let still = |part: El| part.motion(Spring::NONE);
        let (axis, body) = match self.orientation {
            Orientation::Vertical => (Axis::Vertical, col().w_full()),
            Orientation::Horizontal => (Axis::Horizontal, row().items_stretch()),
            Orientation::Grid { .. } => (Axis::Vertical, row().w_full().flex_wrap()),
        };
        let body = list
            .body(still(body.gap(SPACE.inline)))
            .children(rows.iter().map(|row| {
                let inside = content(row);
                self.row(&list, row, inside, send.clone())
            }));
        // The view clips, so a focus ring and a shadow get some room in it.
        let inside = still(col().padding(RING)).child(body);
        let inside = if axis == Axis::Vertical {
            inside.w_full()
        } else {
            inside
        };
        let key = list.view_key();
        let view = still(col().w_full().min_h(0.0).shrink()).no_focus_ring();
        let view = model.area().viewport(view, &key, axis, inside);
        let view = list.surface(view, self.name, &rows, send);
        let whole = still(col().w_full().min_h(0.0).shrink())
            .key(self.key)
            .child(view)
            .children(bars(&self.theme, model.area(), &key, None, 0.0));
        disable_if(model.area().area(whole), self.disabled)
    }

    fn row<S: 'static>(
        &self,
        list: &List,
        line: &Row<'_>,
        content: El,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = &self.theme;
        let radius = t.radii.lg;
        // The shadow of a lifted item draws its edge.
        let (face, edge) = if line.moving {
            let face = elevated(t, SHADOW.popup_near, SHADOW.popup_far);
            (face.no_focus_ring(), t.transparent)
        } else {
            (col().fill(t.surface), t.border)
        };
        let mut face = face
            .radius(radius)
            .border(1.0, edge)
            .transition(Transition::none());
        if line.lit {
            face = face.focus_ring_for(list.view_key(), FOCUS.width, FOCUS.offset, t.focus);
        }
        if line.item.disabled && !self.disabled {
            face = face.opacity(DISABLED);
        }
        let mut inside = row()
            .w_full()
            .grow(1.0)
            .center_y()
            .px(SPACE.group)
            .py(SPACE.stack)
            .gap(SPACE.stack);
        if self.handle {
            // The handle takes the padding around its icon too.
            let side = t.control().icon;
            let grip = row()
                .center()
                .self_stretch()
                .w(side + SPACE.stack * 2.0)
                .mx(-SPACE.stack)
                .my(-SPACE.stack)
                .child(icon(&icons::GRIP, side).color(t.muted));
            inside = inside.child(list.handle(grip, line, send.clone()));
        }
        let content = content.font(text_style(TYPE.body)).color(t.ink);
        let face = face.child(inside.child(content.grow(1.0).min_w(0.0)));
        let motion = spring(MOTION.control, t.motion_scale());
        let face = list.row(restyle(face, self.row_style), line, motion);
        if self.handle {
            face
        } else {
            list.whole(face, line, send)
        }
    }
}
