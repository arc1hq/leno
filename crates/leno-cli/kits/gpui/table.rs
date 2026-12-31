// SPDX-License-Identifier: MIT-0

//! Rows and columns of data. Store a [`Model`] in the view. It holds the
//! order, the selection and the scrolling.

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Bounds, ContentMask, Div, FontFeatures, Hsla, ListSizingBehavior, Pixels,
    Role, SharedString, Stateful, StyleRefinement, Window, canvas, div, fill, prelude::*, px,
    relative,
};
pub use leno_gpui::table::{Cell, Change, Order, Range, Selection, Sort, Table as Model};
use leno_gpui::{
    Side,
    table::{Column, Handler, Options, Parts},
};

use super::{
    bar, icons, scroll_area,
    style::{Theme, halo, restyle, ring, typography},
    theme::{DISABLED, FOCUS, SPACE, inner_radius},
};

type Text = Rc<dyn Fn(Cell) -> SharedString>;
type Face = Box<dyn Fn(Cell, &mut Window, &mut App) -> Option<AnyElement>>;

struct Line {
    column: Column,
    end: bool,
    share: f32,
}

/// A header over rows that scroll under it. Only the rows in view are built.
///
/// It fills the width and shows every row. In a parent with a set height the
/// rows scroll instead.
#[must_use]
pub struct Table {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    lines: Vec<Line>,
    selection: Selection,
    rtl: bool,
    disabled: bool,
    empty: SharedString,
    keys: Option<Rc<dyn Fn(usize) -> SharedString>>,
    face: Option<Face>,
    change: Handler,
    header_style: StyleRefinement,
    row_style: StyleRefinement,
    cell_style: StyleRefinement,
}

impl Table {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            lines: Vec::new(),
            selection: Selection::None,
            rtl: false,
            disabled: false,
            empty: "No rows".into(),
            keys: None,
            face: None,
            change: Rc::new(|_, _, _| {}),
            header_style: StyleRefinement::default(),
            row_style: StyleRefinement::default(),
            cell_style: StyleRefinement::default(),
        }
    }

    pub fn column(self, key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        self.line(key.into(), title.into(), false)
    }

    /// Add a column that lines up at its end, for numbers.
    pub fn column_end(self, key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        self.line(key.into(), title.into(), true)
    }

    fn line(mut self, key: SharedString, title: SharedString, end: bool) -> Self {
        self.lines.push(Line {
            column: Column {
                key,
                title,
                sortable: false,
            },
            end,
            share: 1.,
        });
        self
    }

    /// Give a column a larger or smaller share of the width. Each starts with 1.
    pub fn share(mut self, key: &str, share: f32) -> Self {
        for line in &mut self.lines {
            if line.column.key == key {
                line.share = share.max(0.);
            }
        }
        self
    }

    /// Let people order the rows by these columns. Sort the rows by
    /// [`Model::sort`] before each build.
    pub fn sortable(mut self, keys: &[&str]) -> Self {
        for line in &mut self.lines {
            line.column.sortable = keys.contains(&line.column.key.as_ref());
        }
        self
    }

    pub fn selection(mut self, selection: Selection) -> Self {
        self.selection = selection;
        self
    }

    /// Identify a row wherever sorting moves it, for the picked rows. Without
    /// this a new order drops them.
    pub fn row_key(mut self, key: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.keys = Some(Rc::new(key));
        self
    }

    /// Draw a cell as something other than its text.
    pub fn draw_cell(
        mut self,
        draw: impl Fn(Cell, &mut Window, &mut App) -> Option<AnyElement> + 'static,
    ) -> Self {
        self.face = Some(Box::new(draw));
        self
    }

    /// Hear about a new order or selection once the model has it.
    pub fn on_change(
        mut self,
        on_change: impl Fn(Change, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Rc::new(on_change);
        self
    }

    /// Shown when there is no row.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }

    /// Order the columns from right to left.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every title in the header.
    pub fn style_header(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.header_style = style(self.header_style);
        self
    }

    /// Restyle every row. The rows keep the height in the theme's metrics.
    pub fn style_row(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row_style = style(self.row_style);
        self
    }

    pub fn style_cell(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.cell_style = style(self.cell_style);
        self
    }

    /// `text` gives what a cell says, which is also what gets copied.
    pub fn build(
        self,
        rows: usize,
        model: &Model,
        text: impl Fn(Cell) -> SharedString + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = self.theme;
        let m = t.metrics.table;
        let text: Text = Rc::new(text);
        let parts = model.layout(
            Options {
                name: self.name.clone(),
                columns: self.lines.iter().map(|line| line.column.clone()).collect(),
                rows,
                height: m.row,
                selection: self.selection,
                rtl: self.rtl,
                disabled: self.disabled,
                keys: self.keys.clone(),
                text: text.clone(),
                change: self.change.clone(),
            },
            window,
            cx,
        );
        let radius = t.radii.xl;
        let key = self.key.clone();
        let tabular = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let root = typography(div(), m.cell)
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .max_h_full()
            .p(px(m.inset))
            .rounded(px(radius))
            .bg(t.soft)
            .text_color(t.ink)
            .font_features(tabular)
            .when(self.disabled, |el| el.opacity(DISABLED));
        let status = parts.status().map(|text| {
            div()
                .id("status")
                .role(Role::Status)
                .aria_label(text)
                .absolute()
                .size_0()
        });
        let bare = match self.selection {
            Selection::None => model.area().is_focus_visible(window),
            Selection::Row | Selection::Cell => rows == 0 && model.is_focus_visible(window),
        };
        let header = self.header(&parts);
        let (rtl, empty) = (self.rtl, self.empty.clone());
        let ringed = model.is_focus_visible(window);
        // A dimmed panel would show its shadow through its fill.
        let panel = div()
            .when(!self.disabled, |el| bar::key(el, &t))
            .bg(t.surface)
            .rounded(px(inner_radius(radius, m.inset)))
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_hidden();
        let panel = if rows == 0 {
            panel.child(message(&t, empty))
        } else {
            let body = Body {
                table: self,
                parts: parts.clone(),
                model: model.clone(),
                text,
                rows,
                ringed,
            };
            let list = parts
                .list(move |row, window, cx| body.row(row, window, cx))
                .with_sizing_behavior(ListSizingBehavior::Infer)
                .w_full()
                .min_h_0();
            panel.child(list).child(scroll_area::bars(
                &t,
                model.area(),
                rtl,
                StyleRefinement::default(),
            ))
        };
        let root = root.child(header).child(panel).children(status);
        let root = parts.root(root, window);
        root.when(bare, |el| el.child(halo(&t, radius)))
    }

    fn header(&self, parts: &Parts) -> Stateful<Div> {
        let m = self.theme.metrics.table;
        let titles = self.lines.iter().enumerate().map(|(at, line)| {
            let cell = typography(self.cell(line), m.heading)
                .text_color(self.theme.muted)
                .id(("title", at));
            let cell = restyle(cell, &self.header_style);
            let title = line.column.title.clone();
            let cell = if line.column.sortable {
                cell.child(self.sorter(parts, at, line, title))
            } else {
                cell.child(div().min_w_0().truncate().child(title))
            };
            parts.title(cell, at)
        });
        let row = div()
            .id("header")
            .flex()
            .flex_none()
            .when(self.rtl, Styled::flex_row_reverse)
            .w_full()
            .h(px(m.header))
            .children(titles);
        parts.header(row)
    }

    /// A box that holds one column's share of a row.
    fn cell(&self, line: &Line) -> Div {
        // The end of a line is on the left when the table reads from the right.
        let right = line.end != self.rtl;
        div()
            .relative()
            .flex()
            .items_center()
            .flex_grow(line.share)
            .flex_shrink(1.)
            .flex_basis(relative(0.))
            .min_w_0()
            .h_full()
            .px(px(self.theme.metrics.table.padding))
            .when(right, Styled::justify_end)
    }

    fn sorter(&self, parts: &Parts, at: usize, line: &Line, title: SharedString) -> Stateful<Div> {
        let t = &self.theme;
        let order = parts.order(at);
        let icon = match order {
            Some(Order::Ascending) => &icons::ARROW_UP,
            Some(Order::Descending) => &icons::ARROW_DOWN,
            None => &icons::CARET_UP_DOWN,
        };
        let key = format!("{}-sort-{}", self.key, line.column.key);
        let side = t.metrics.table.heading.size;
        // The label keeps to the column's edge, so the icon goes inside.
        let inward = line.end != self.rtl;
        let button = div()
            .id("sort")
            .debug_selector(move || key)
            .flex()
            .items_center()
            .min_w_0()
            .mx(px(-SPACE.stack))
            .px(px(SPACE.stack))
            .py(px(SPACE.tight))
            .gap(px(SPACE.tight))
            .rounded(px(t.radii.md))
            .when(inward, Styled::flex_row_reverse)
            .when(order.is_some(), |el| el.text_color(t.ink))
            .when(!self.disabled, |el| {
                el.hover(|s| s.bg(t.item_highlight).text_color(t.ink))
                    .focus_visible(|s| s.shadow(vec![ring(t.focus, FOCUS.width).inset()]))
            })
            .child(div().min_w_0().truncate().child(title))
            .child(div().flex_none().size(px(side)).child(icon.fitted()));
        parts.sorter(button, at)
    }
}

fn message(t: &Theme, text: SharedString) -> Stateful<Div> {
    let m = t.metrics.table;
    div()
        .id("empty")
        .debug_selector(|| "empty".into())
        .role(Role::Status)
        .aria_label(text.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w_full()
        .h(px(m.row * 2.))
        .px(px(m.padding))
        .text_color(t.muted)
        .child(div().min_w_0().truncate().child(text))
}

/// What the list needs to draw rows after the build.
struct Body {
    table: Table,
    parts: Parts,
    model: Model,
    text: Text,
    rows: usize,
    ringed: bool,
}

impl Body {
    fn row(&self, row: usize, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let t = &self.table.theme;
        let m = t.metrics.table;
        let tint = if self.parts.is_picked(row) {
            Some(t.pressed)
        } else if self.parts.is_hovered(row) {
            Some(t.item_highlight)
        } else {
            None
        };
        let key = format!("{}-row-{row}", self.table.key);
        let line = div()
            .relative()
            .flex()
            .when(self.table.rtl, Styled::flex_row_reverse)
            .w_full();
        let cells = self.table.lines.iter().enumerate();
        let cells = cells.map(|(col, line)| self.cell(Cell::new(row, col), line, window, cx));
        let line = restyle(line, &self.table.row_style)
            .h(px(m.row))
            .id(("row", row))
            .debug_selector(move || key)
            .children(tint.map(|tint| self.tint(tint)))
            .children(cells.collect::<Vec<_>>());
        let ringed = self.ringed
            && self.table.selection == Selection::Row
            && self.parts.is_active(Cell::new(row, 0));
        let line = line.when(ringed, |el| {
            let ring = self.outline().border(px(FOCUS.width));
            el.child(self.corners(ring, row, true, true))
        });
        self.parts.row(line, row)
    }

    fn cell(&self, at: Cell, line: &Line, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let t = &self.table.theme;
        let drawn = self.table.face.as_ref();
        let drawn = drawn.and_then(|draw| draw(at, window, cx));
        let content = drawn.unwrap_or_else(|| {
            let text = (self.text)(at);
            div().min_w_0().truncate().child(text).into_any_element()
        });
        let seam = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(t.metrics.separator))
            .bg(t.border);
        let key = format!("{}-cell-{}-{}", self.table.key, at.row, at.col);
        let selected = self.parts.is_selected(at);
        let cell = restyle(self.table.cell(line), &self.table.cell_style)
            .id(("cell", at.col))
            .debug_selector(move || key)
            .when(selected, |el| el.child(self.tint(t.pressed)))
            .when(at.row + 1 < self.rows, |el| el.child(seam))
            .child(content)
            .children(self.edge(at));
        self.parts.cell(cell, at)
    }

    /// The outline of the range where it passes this cell, or of the active cell.
    fn edge(&self, at: Cell) -> Option<Div> {
        if self.table.selection != Selection::Cell {
            return None;
        }
        let active = self.parts.is_active(at);
        let edges = self.parts.edges(at);
        let first = at.col == 0;
        let last = at.col + 1 == self.table.lines.len();
        let (left, right) = if self.table.rtl {
            (last, first)
        } else {
            (first, last)
        };
        if active && (self.ringed || self.model.range().is_none_or(single)) {
            let width = if self.ringed { FOCUS.width } else { LINE };
            let ring = self.outline().border(px(width));
            return Some(self.corners(ring, at.row, left, right));
        }
        if edges.is_empty() {
            return None;
        }
        let ring = edges.iter().fold(self.outline(), |el, side| {
            // Edges are named for a table that reads from the left.
            match side {
                Side::Top => el.border_t(px(LINE)),
                Side::Bottom => el.border_b(px(LINE)),
                Side::Left if self.table.rtl => el.border_r(px(LINE)),
                Side::Right if self.table.rtl => el.border_l(px(LINE)),
                Side::Left => el.border_l(px(LINE)),
                Side::Right => el.border_r(px(LINE)),
            }
        });
        Some(self.corners(ring, at.row, left, right))
    }

    fn outline(&self) -> Div {
        div()
            .absolute()
            .inset_0()
            .border_color(self.table.theme.focus)
    }

    /// Round the corners that meet the corners of the panel.
    fn corners(&self, el: Div, row: usize, left: bool, right: bool) -> Div {
        let radius = px(self.radius());
        let (top, bottom) = (row == 0, row + 1 == self.rows);
        el.when(top && left, |el| el.rounded_tl(radius))
            .when(top && right, |el| el.rounded_tr(radius))
            .when(bottom && left, |el| el.rounded_bl(radius))
            .when(bottom && right, |el| el.rounded_br(radius))
    }

    fn radius(&self) -> f32 {
        let t = &self.table.theme;
        inner_radius(t.radii.xl, t.metrics.table.inset)
    }

    /// Fill a row or a cell. GPUI clips to a rectangle, so this paints the
    /// whole panel behind a clip to keep the fill inside the panel's corners.
    fn tint(&self, color: Hsla) -> impl IntoElement + use<> {
        let (model, radius) = (self.model.clone(), self.radius());
        let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            let view = model.area().handle().bounds();
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                window.paint_quad(fill(view, color).corner_radii(px(radius)));
            });
        };
        canvas(|_, _, _| (), paint).absolute().inset_0().size_full()
    }
}

const LINE: f32 = 1.;

fn single(range: Range) -> bool {
    range.top == range.bottom && range.left == range.right
}
