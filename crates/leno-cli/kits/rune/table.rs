// SPDX-License-Identifier: MIT-0

//! Rows and columns of data. Keep a [`Model`] in app state. It holds the
//! order, the selection and the scrolling.

use super::bar;
use super::icons;
use super::scroll_area::bars;
use super::style::{Theme, disable_if, label, text_style};
use super::theme::{self, FOCUS, SPACE, inner_radius};
use leno_rune::table::{Table as Layout, order, view_key};
use rune::{Color, El, LiveRegion, Spring, Transition, Tx, col, el, icon, row, text};
use std::rc::Rc;

pub use leno_rune::table::{Cell, Change, Model, Order, Range, Selection, Sort};

type Style = Rc<dyn Fn(El) -> El>;

type Key<S> = Rc<dyn Fn(&S, usize) -> String>;

type Face<S> = Rc<dyn Fn(&S, Cell) -> Option<El>>;

/// The outline of the selected cells.
const LINE: f32 = 1.0;

#[derive(Clone)]
struct Line {
    key: String,
    title: String,
    end: bool,
    sortable: bool,
    share: f32,
}

/// A header over rows that scroll under it. Only the rows in view are built.
///
/// It fills the width and shows every row. In a parent with a set height the
/// rows scroll instead.
#[must_use]
pub struct Table<S> {
    theme: Theme,
    key: String,
    name: String,
    lines: Vec<Line>,
    selection: Selection,
    disabled: bool,
    empty: String,
    keys: Option<Key<S>>,
    face: Option<Face<S>>,
    header_style: Option<Style>,
    row_style: Option<Style>,
    cell_style: Option<Style>,
}

impl<S: 'static> Table<S> {
    pub fn new(theme: Theme, key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            lines: Vec::new(),
            selection: Selection::None,
            disabled: false,
            empty: "No rows".into(),
            keys: None,
            face: None,
            header_style: None,
            row_style: None,
            cell_style: None,
        }
    }

    pub fn column(self, key: impl Into<String>, title: impl Into<String>) -> Self {
        self.line(key.into(), title.into(), false)
    }

    /// Add a column that lines up at its end, for numbers.
    pub fn column_end(self, key: impl Into<String>, title: impl Into<String>) -> Self {
        self.line(key.into(), title.into(), true)
    }

    fn line(mut self, key: String, title: String, end: bool) -> Self {
        self.lines.push(Line {
            key,
            title,
            end,
            sortable: false,
            share: 1.0,
        });
        self
    }

    /// Give a column a larger or smaller share of the width. Each starts with 1.
    pub fn share(mut self, key: &str, share: f32) -> Self {
        for line in &mut self.lines {
            if line.key == key {
                line.share = share.max(0.0);
            }
        }
        self
    }

    /// Let people order the rows by these columns. Sort the rows by
    /// [`Model::sort`] when `build` reports [`Change::Sort`].
    pub fn sortable(mut self, keys: &[&str]) -> Self {
        for line in &mut self.lines {
            line.sortable = keys.contains(&line.key.as_str());
        }
        self
    }

    pub fn selection(mut self, selection: Selection) -> Self {
        self.selection = selection;
        self
    }

    /// Identify a row wherever sorting moves it, for the picked rows. Without
    /// this a new order drops them.
    pub fn row_key(mut self, key: impl Fn(&S, usize) -> String + 'static) -> Self {
        self.keys = Some(Rc::new(key));
        self
    }

    /// Draw a cell as something other than its text.
    pub fn draw_cell(mut self, draw: impl Fn(&S, Cell) -> Option<El> + 'static) -> Self {
        self.face = Some(Rc::new(draw));
        self
    }

    /// Shown when there is no row.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every title in the header.
    pub fn style_header(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.header_style = Some(Rc::new(style));
        self
    }

    /// Restyle every row. The rows keep the height in the theme's metrics.
    pub fn style_row(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.row_style = Some(Rc::new(style));
        self
    }

    /// Restyle every cell. A cell arrives with its selected fill.
    pub fn style_cell(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.cell_style = Some(Rc::new(style));
        self
    }

    /// `text` gives what a cell says, which is also what gets copied. `changed`
    /// hears about a new order or selection once the model has it.
    pub fn build(
        self,
        rows: usize,
        model: &Model,
        text: impl Fn(&S, Cell) -> String + 'static,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        changed: impl Fn(&mut S, Change, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let m = t.metrics.table;
        let layout = Layout {
            id: self.key.clone(),
            selection: self.selection,
            shares: self.lines.iter().map(|line| line.share).collect(),
            rows,
            height: m.row,
            keys: self.keys.clone(),
            text: Rc::new(text),
        };
        let view_key = view_key(&self.key);
        let header = self.header(&layout, model, &get, &changed);
        let radius = inner_radius(t.radii.xl, m.inset);
        let still = |part: El| part.motion(Spring::NONE);
        let panel = still(bar::panel(col(), &t, m.inset)).min_h(0.0).shrink();
        // The shadow of the panel lies outside its clip.
        let inside = still(col())
            .w_full()
            .min_h(0.0)
            .shrink()
            .clip_corners([radius; 4]);
        let disabled = self.disabled;
        let ringed = match self.selection {
            Selection::None => view_key.clone(),
            Selection::Row | Selection::Cell => self.key.clone(),
        };
        let bare = rows == 0 || self.selection == Selection::None;
        let tray = still(col())
            .label(self.name.as_str())
            .w_full()
            .min_h(0.0)
            .max_h_full()
            .shrink()
            .padding(m.inset)
            .radius(t.radii.xl)
            .fill(t.soft);
        let inside = if rows == 0 {
            inside.child(message(&t, &self.empty))
        } else {
            let marks = self.marks(&layout, model);
            let body = Body {
                table: self,
                layout: layout.clone(),
                model: model.clone(),
                get: get.clone(),
                changed: changed.clone(),
            };
            let view = still(col().w_full().min_h(0.0).shrink()).no_focus_ring();
            let hear = changed.clone();
            let draw = move |s: &S, at| body.row(s, at);
            inside
                .child(layout.body(view, marks, model, draw, get.clone(), hear))
                .children(bars(&t, model.area(), &view_key, None, 0.0))
        };
        let tray = tray.child(header).child(panel.child(inside));
        let tray = if bare {
            tray.focus_ring_for(ringed, FOCUS.width, FOCUS.offset, t.focus)
        } else {
            tray
        };
        disable_if(layout.root(tray, model, get, changed), disabled)
    }

    fn header(
        &self,
        layout: &Layout<S>,
        model: &Model,
        get: &(impl Fn(&mut S) -> &mut Model + Clone + 'static),
        changed: &(impl Fn(&mut S, Change, &mut Tx) + Clone + 'static),
    ) -> El {
        let t = &self.theme;
        let m = t.metrics.table;
        let titles = self.lines.iter().enumerate().map(|(at, line)| {
            let cell = self.cell(line).label(line.title.as_str());
            let cell = if line.sortable {
                let button = self.sorter(line, model);
                let button = layout.sorter(button, &line.key, get.clone(), changed.clone());
                cell.px((m.padding - SPACE.stack).max(0.0)).child(button)
            } else {
                cell.child(name(&line.title, m.heading, t.muted).a11y_hidden())
            };
            restyle(
                layout.title(cell, at, &line.key, model),
                self.header_style.as_ref(),
            )
        });
        row()
            .role("row")
            .row_index(1)
            .w_full()
            .h(m.header)
            .children(titles.collect::<Vec<_>>())
    }

    /// A box that holds one column's share of a row.
    fn cell(&self, line: &Line) -> El {
        let cell = row()
            .w_frac(self.part(line.share))
            .min_w(0.0)
            .h_full()
            .center_y()
            .px(self.theme.metrics.table.padding);
        if line.end { cell.justify_end() } else { cell }
    }

    /// A share as a fraction of the width.
    fn part(&self, share: f32) -> f32 {
        let total: f32 = self.lines.iter().map(|line| line.share).sum();
        if total > 0.0 { share / total } else { 0.0 }
    }

    fn sorter(&self, line: &Line, model: &Model) -> El {
        let t = &self.theme;
        let font = t.metrics.table.heading;
        let order = order(model, &line.key);
        let (glyph, color) = match order {
            Some(Order::Ascending) => (&icons::ARROW_UP, t.ink),
            Some(Order::Descending) => (&icons::ARROW_DOWN, t.ink),
            None => (&icons::CARET_UP_DOWN, t.muted),
        };
        let parts = [
            name(&line.title, font, color).a11y_hidden(),
            icon(glyph, font.size).color(color).a11y_hidden(),
        ];
        let button = row()
            .key(format!("{}-sort-{}", self.key, line.key))
            .label(line.title.as_str())
            .min_w(0.0)
            .shrink()
            .center_y()
            .gap(SPACE.tight)
            .px(SPACE.stack)
            .py(SPACE.tight)
            .radius(t.radii.md)
            .hover_fill(t.item_highlight)
            .focus_ring(FOCUS.width, -FOCUS.width, t.focus);
        // The label keeps to the column's edge, so the icon goes inside.
        if line.end {
            let [title, icon] = parts;
            button.child(icon).child(title)
        } else {
            button.children(parts)
        }
    }

    /// The outline of the selected cells, and the ring of the active one while
    /// the keyboard has the table.
    fn marks(&self, layout: &Layout<S>, model: &Model) -> Vec<El> {
        let Some((range, cell)) = model.range().zip(model.active()) else {
            return Vec::new();
        };
        let last = Cell::new(
            layout.rows.saturating_sub(1),
            self.lines.len().saturating_sub(1),
        );
        let clamped = |range: Range| Range {
            top: range.top.min(last.row),
            bottom: range.bottom.min(last.row),
            left: range.left.min(last.col),
            right: range.right.min(last.col),
        };
        let ring = |mark: El| {
            let t = &self.theme;
            mark.focus_ring_for(self.key.clone(), FOCUS.width, -FOCUS.width, t.focus)
        };
        let active = Range {
            top: cell.row,
            bottom: cell.row,
            left: cell.col,
            right: cell.col,
        };
        match self.selection {
            Selection::None => Vec::new(),
            Selection::Row => {
                let whole = Range {
                    left: 0,
                    right: last.col,
                    ..active
                };
                vec![self.mark(clamped(whole), last, ring)]
            }
            Selection::Cell => vec![
                self.mark(clamped(range), last, |mark| {
                    mark.border(LINE, self.theme.focus)
                }),
                self.mark(clamped(active), last, ring),
            ],
        }
    }

    /// Place a mark over some cells, with round corners where the panel has them.
    fn mark(&self, range: Range, last: Cell, draw: impl Fn(El) -> El) -> El {
        let m = self.theme.metrics.table;
        let radius = inner_radius(self.theme.radii.xl, m.inset);
        let round = |at: bool| if at { radius } else { 0.0 };
        let (top, bottom) = (range.top == 0, range.bottom == last.row);
        let (left, right) = (range.left == 0, range.right == last.col);
        let share = |from: usize, to: usize| -> f32 {
            let lines = self.lines.get(from..to).into_iter().flatten();
            lines.map(|line| line.share).sum()
        };
        let part = |share: f32| el().w_frac(self.part(share)).h_full().motion(Spring::NONE);
        let face = part(share(range.left, range.right.saturating_add(1))).corners([
            round(top && left),
            round(top && right),
            round(bottom && right),
            round(bottom && left),
        ]);
        let rows = |count: usize| (0..count).fold(0.0, |height, _| height + m.row);
        row()
            .pin(Some(0.0), Some(rows(range.top)), Some(0.0), None)
            .h(rows(
                range.bottom.saturating_add(1).saturating_sub(range.top),
            ))
            .motion(Spring::NONE)
            .transition(Transition::none())
            .a11y_hidden()
            .child(part(share(0, range.left)))
            .child(draw(face))
    }
}

fn restyle(part: El, style: Option<&Style>) -> El {
    match style {
        Some(style) => style(part),
        None => part,
    }
}

fn name(value: &str, font: theme::Text, color: Color) -> El {
    label(value, font, color).min_w(0.0).shrink().truncate()
}

fn message(t: &Theme, words: &str) -> El {
    let m = t.metrics.table;
    row()
        .key("empty")
        .role("status")
        .live_region(LiveRegion::Polite)
        .label(words)
        .w_full()
        .h(m.row * 2.0)
        .px(m.padding)
        .center()
        .child(name(words, m.cell, t.muted).a11y_hidden())
}

/// What the rows need when they are built after the view.
struct Body<S, G, C> {
    table: Table<S>,
    layout: Layout<S>,
    model: Model,
    get: G,
    changed: C,
}

impl<S, G, C> Body<S, G, C>
where
    S: 'static,
    G: Fn(&mut S) -> &mut Model + Clone + 'static,
    C: Fn(&mut S, Change, &mut Tx) + Clone + 'static,
{
    fn row(&self, s: &S, at: usize) -> El {
        let t = &self.table.theme;
        let line = row().w_full().transition(Transition::none());
        let line = if self.layout.is_picked(s, at, &self.model) {
            line.fill(t.pressed)
        } else if !self.table.disabled && self.layout.is_hovered(at, &self.model) {
            line.fill(t.item_highlight)
        } else {
            line
        };
        let cells = self.table.lines.iter().enumerate();
        let line = restyle(line, self.table.row_style.as_ref())
            .children(cells.map(|(col, line)| self.cell(s, Cell::new(at, col), line)));
        let line = if at.saturating_add(1) < self.layout.rows {
            let seam = el()
                .pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(t.metrics.separator)
                .fill(t.border);
            line.child(seam)
        } else {
            line
        };
        let (get, changed) = (self.get.clone(), self.changed.clone());
        self.layout.row(line, s, at, &self.model, get, changed)
    }

    fn cell(&self, s: &S, at: Cell, line: &Line) -> El {
        let t = &self.table.theme;
        let drawn = self.table.face.as_ref().and_then(|draw| draw(s, at));
        let content = drawn.unwrap_or_else(|| {
            let font = text_style(t.metrics.table.cell).features("'tnum' 1");
            text((self.layout.text)(s, at))
                .font(font)
                .color(t.ink)
                .min_w(0.0)
                .shrink()
                .truncate()
                .a11y_hidden()
        });
        let cell = self.table.cell(line).motion(Spring::NONE);
        let cell = if self.layout.selection == Selection::Cell
            && self.layout.is_selected(at, &self.model)
        {
            cell.fill(t.pressed)
        } else {
            cell
        };
        let cell = restyle(cell, self.table.cell_style.as_ref()).child(content);
        self.layout.cell(cell, s, at, &self.model)
    }
}
