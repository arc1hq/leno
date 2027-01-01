// SPDX-License-Identifier: MIT-0

//! Items that people put in order by dragging or with the keyboard. Store a
//! [`Model`] in the view.

use gpui::{App, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px};
pub use leno_gpui::reorder::{
    Change, Handler, Item, Orientation, Place, Reorder as Model, Row, sort_to,
};
use leno_gpui::{reorder::Options, scroll_area::Axis};

use super::{
    icons,
    popup::{RING, elevation},
    scroll_area,
    style::{Theme, halo, restyle, typography},
    theme::{DISABLED, MOTION, SHADOW, SPACE, TYPE},
};

/// A list with one Tab stop. Space picks up an item, and the arrow keys move it.
///
/// It fills the width and shows every item. In a parent with a set height it
/// scrolls instead, also while an item is dragged to an edge.
#[must_use]
pub struct Sortable {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    orientation: Orientation,
    group: Vec<String>,
    handle: bool,
    rtl: bool,
    disabled: bool,
    row_style: StyleRefinement,
}

impl Sortable {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            orientation: Orientation::Vertical,
            group: Vec::new(),
            handle: true,
            rtl: false,
            disabled: false,
            row_style: StyleRefinement::default(),
        }
    }

    /// Lay the items out in a row, or in a grid that wraps. Give the items of a
    /// grid a width with [`style_row`](Self::style_row).
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Move these items together when one of them is picked up, such as the
    /// selected ones.
    pub fn group<K: Into<String>>(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.group = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Without a handle the whole item drags. A finger on it scrolls, and drags
    /// once it has rested.
    pub fn handle(mut self, handle: bool) -> Self {
        self.handle = handle;
        self
    }

    /// Start from the right, and swap Left and Right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every item.
    pub fn style_row(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row_style = style(self.row_style);
        self
    }

    /// `content` fills an item beside its handle. Apply each [`Change`] to your
    /// own data in the handler, such as with [`sort_to`].
    pub fn build<E: IntoElement>(
        self,
        items: &[Item],
        model: &Model,
        mut content: impl FnMut(&Row<'_>, &mut Window, &mut App) -> E,
        on_move: Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let key = self.key.clone();
        let list = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .max_h_full()
            .when(self.disabled, |el| el.opacity(DISABLED));
        let options = Options {
            orientation: self.orientation,
            group: &self.group,
            handle: self.handle,
            motion: MOTION.control.seconds * t.motion_scale(),
            rtl: self.rtl,
            disabled: self.disabled,
            ..Options::new(&self.key, &self.name, items)
        };
        let face = |row: Row<'_>, handle, window: &mut Window, cx: &mut App| {
            let inside = content(&row, window, cx).into_any_element();
            self.row(&row, handle).child(inside)
        };
        let (list, rows) = model.bind(list, options, face, on_move, window, cx);
        let rows = rows.flex().flex_none().gap(px(SPACE.inline));
        let (axis, rows) = match self.orientation {
            Orientation::Vertical => (Axis::Vertical, rows.flex_col().w_full()),
            Orientation::Horizontal => (
                Axis::Horizontal,
                rows.min_w_full().when(self.rtl, Styled::flex_row_reverse),
            ),
            Orientation::Grid { .. } => (
                Axis::Vertical,
                rows.flex_wrap()
                    .w_full()
                    .when(self.rtl, Styled::flex_row_reverse),
            ),
        };
        // The view clips, so a focus ring and a shadow get some room in it.
        let view = div().id("view").flex().p(px(RING)).min_h_0();
        let view = match axis {
            Axis::Horizontal => view,
            Axis::Vertical | Axis::Both => view.flex_col(),
        }
        .child(rows);
        list.child(model.area().view(view, axis))
            .child(scroll_area::bars(
                t,
                model.area(),
                self.rtl,
                StyleRefinement::default(),
            ))
    }

    fn row(&self, row: &Row<'_>, handle: Div) -> Div {
        let t = &self.theme;
        let radius = t.radii.lg;
        let face = typography(div(), TYPE.body)
            .relative()
            .flex()
            .items_center()
            .when(self.rtl, Styled::flex_row_reverse)
            .flex_none()
            .px(px(SPACE.group))
            .py(px(SPACE.stack))
            .gap(px(SPACE.stack))
            .rounded(px(radius))
            .border_1()
            .border_color(t.border)
            .bg(t.surface)
            .text_color(t.ink)
            .when(row.item.disabled && !self.disabled, |el| {
                el.opacity(DISABLED)
            })
            // The shadow of a lifted item draws its edge.
            .when(row.moving, |el| {
                el.border_color(t.transparent).shadow(elevation(
                    t,
                    SHADOW.popup_near,
                    SHADOW.popup_far,
                ))
            });
        let face = restyle(face, &self.row_style).when(row.focused, |el| el.child(halo(t, radius)));
        if !self.handle {
            return face;
        }
        // The handle takes the padding around its icon too.
        let icon = t.control().icon;
        face.child(
            handle
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .self_stretch()
                .w(px(icon + SPACE.stack * 2.))
                .mx(px(-SPACE.stack))
                .my(px(-SPACE.stack))
                .text_color(t.muted)
                .child(icons::GRIP.turned(icon, 0.)),
        )
    }
}
