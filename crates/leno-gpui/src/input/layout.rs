use super::{Access, Editor, document::Document, pointer};
use gpui::{
    App, Bounds, ContentMask, ElementInputHandler, Entity, Hsla, IntoElement, Pixels, Point,
    SharedString, Styled, TextAlign, TextRun, Window, WrappedLine, fill, point, px, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// A soft wrap puts one index at the end of a row and at the start of the next.
/// `upstream` selects the earlier row.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Caret {
    pub index: usize,
    pub upstream: bool,
}

impl From<usize> for Caret {
    fn from(index: usize) -> Self {
        Self {
            index,
            upstream: false,
        }
    }
}

/// One visual line. `left` is its offset inside the unwrapped paragraph.
struct Row {
    paragraph: usize,
    paragraph_start: usize,
    range: Range<usize>,
    left: Pixels,
    width: Pixels,
    top: Pixels,
    soft: bool,
}

const BULLET: char = '\u{2022}';

/// One bullet for each character of hidden text.
pub(super) struct Mask {
    text: SharedString,
    /// Where each character starts in the real text, and where the last one ends.
    stops: Vec<usize>,
}

impl Mask {
    pub fn new(text: &str) -> Self {
        let mut stops: Vec<_> = text.grapheme_indices(true).map(|(at, _)| at).collect();
        let bullets = String::from(BULLET).repeat(stops.len());
        stops.push(text.len());
        Self {
            text: bullets.into(),
            stops,
        }
    }

    pub fn into_text(self) -> SharedString {
        self.text
    }

    /// Text of the same UTF-16 length, which keeps an input method's offsets valid.
    pub fn units(text: &str) -> String {
        String::from(BULLET).repeat(text.encode_utf16().count())
    }

    fn shown(&self, index: usize) -> usize {
        let next = self.stops.partition_point(|stop| *stop <= index);
        next.saturating_sub(1) * BULLET.len_utf8()
    }

    fn real(&self, shown: usize) -> usize {
        let last = self.stops.last().copied().unwrap_or_default();
        let at = shown / BULLET.len_utf8();
        self.stops.get(at).copied().unwrap_or(last)
    }
}

/// How a field presents its text.
pub(super) struct Look {
    pub hint: SharedString,
    pub placeholder: Option<Hsla>,
    pub selection: Option<Hsla>,
}

pub(super) struct Layout {
    paragraphs: Vec<WrappedLine>,
    rows: Vec<Row>,
    mask: Option<Mask>,
    focused: bool,
    pub row_height: Pixels,
    pub viewport: Bounds<Pixels>,
    pub scroll: Point<Pixels>,
}

fn rows(paragraphs: &[WrappedLine], height: Pixels) -> Vec<Row> {
    let mut rows = Vec::with_capacity(paragraphs.len());
    let mut top = px(0.);
    let mut paragraph_start = 0;
    for (paragraph, line) in paragraphs.iter().enumerate() {
        let breaks = line.wrap_boundaries().iter().filter_map(|wrap| {
            let glyph = line.runs().get(wrap.run_ix)?.glyphs.get(wrap.glyph_ix)?;
            Some((glyph.index, glyph.position.x, true))
        });
        let last = (line.len(), line.unwrapped_layout.width, false);
        let (mut start, mut left) = (0, px(0.));
        for (end, right, soft) in breaks.chain([last]) {
            rows.push(Row {
                paragraph,
                paragraph_start,
                range: paragraph_start + start..paragraph_start + end,
                left,
                width: right - left,
                top,
                soft,
            });
            (start, left) = (end, right);
            top += height;
        }
        paragraph_start += line.len() + 1;
    }
    rows
}

impl Layout {
    fn shape(editor: &Editor, bounds: Bounds<Pixels>, look: &Look, window: &Window) -> Self {
        let style = window.text_style();
        let value = &editor.document;
        let multiline = value.is_multiline();
        let mask = editor.is_masked().then(|| Mask::new(value.text()));
        let (text, color) = if value.text().is_empty() {
            (
                look.hint.clone(),
                look.placeholder
                    .unwrap_or_else(|| style.color.opacity(0.55)),
            )
        } else {
            let text = mask.as_ref().map_or(value.text(), |mask| &mask.text);
            (text.clone(), style.color)
        };
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let width = (bounds.size.width - px(1.)).max(px(0.));
        let paragraphs: Vec<_> = window
            .text_system()
            .shape_text(text, font_size, &[run], multiline.then_some(width), None)
            .map_or_else(|_| Vec::new(), |lines| lines.into_iter().collect());
        let row_height = if multiline {
            window.line_height()
        } else {
            bounds.size.height
        };
        let focused = editor.focus.is_focused(window);
        let previous = editor.layout.as_ref();
        let reveal = editor.reveal || !previous.is_some_and(|layout| layout.focused);
        let mut layout = Self {
            rows: rows(&paragraphs, row_height),
            paragraphs,
            mask,
            focused,
            row_height,
            viewport: bounds,
            scroll: previous.map_or_else(Point::default, |layout| layout.scroll),
        };
        if multiline {
            layout.scroll.x = px(0.);
            if focused
                && reveal
                && let Some(row) = layout.row(editor.caret())
            {
                let lowest = row.top + row_height - bounds.size.height;
                layout.scroll.y = layout.scroll.y.max(lowest).min(row.top);
            }
            layout.scroll_to(layout.scroll.y);
        } else if focused && let Some(row) = layout.row(layout.shown(editor.caret())) {
            let caret = layout.x(row, layout.shown(editor.caret()).index);
            layout.scroll.x = layout
                .scroll
                .x
                .max(caret - width)
                .min(caret)
                .min(row.width - width)
                .max(px(0.));
        } else {
            layout.scroll = Point::default();
        }
        if editor.display.centered
            && let Some(row) = layout.rows.first().filter(|row| row.width < width)
        {
            layout.scroll.x = (row.width - width) / 2.;
        }
        layout
    }

    fn shown(&self, caret: Caret) -> Caret {
        Caret {
            index: self
                .mask
                .as_ref()
                .map_or(caret.index, |mask| mask.shown(caret.index)),
            ..caret
        }
    }

    /// Clamp and apply a vertical offset. Returns whether it moved.
    pub fn scroll_to(&mut self, y: Pixels) -> bool {
        let y = y.min(self.height() - self.viewport.size.height).max(px(0.));
        let moved = y != self.scroll.y;
        self.scroll.y = y;
        moved
    }

    fn height(&self) -> Pixels {
        self.rows
            .last()
            .map_or(px(0.), |row| row.top + self.row_height)
    }

    fn row(&self, caret: Caret) -> Option<&Row> {
        let next = self
            .rows
            .partition_point(|row| row.range.start <= caret.index);
        let at = next.saturating_sub(1);
        let previous = at.checked_sub(1).and_then(|at| self.rows.get(at));
        match previous {
            Some(row) if caret.upstream && row.soft && row.range.end == caret.index => Some(row),
            Some(_) | None => self.rows.get(at),
        }
    }

    fn row_at(&self, y: Pixels) -> Option<&Row> {
        let next = self.rows.partition_point(|row| row.top <= y);
        self.rows.get(next.saturating_sub(1))
    }

    fn x(&self, row: &Row, index: usize) -> Pixels {
        self.paragraphs.get(row.paragraph).map_or(px(0.), |line| {
            line.unwrapped_layout
                .x_for_index(index - row.paragraph_start)
        }) - row.left
    }

    pub fn caret_x(&self, caret: Caret) -> Pixels {
        self.row(caret)
            .map_or(px(0.), |row| self.x(row, caret.index))
    }

    fn place(&self, row: &Row, left: Pixels, right: Pixels) -> Bounds<Pixels> {
        let origin = self.viewport.origin - self.scroll;
        let (left, right) = (origin.x + left, origin.x + right);
        Bounds::new(
            point(left.min(right), origin.y + row.top),
            size(
                (left.max(right) - left.min(right)).max(px(1.)),
                self.row_height,
            ),
        )
    }

    /// Bounds on each visual line of a range. A selected line break shows as a short tail.
    pub fn fragments(
        &self,
        range: &Range<usize>,
        upstream: bool,
    ) -> impl Iterator<Item = Bounds<Pixels>> {
        let shown = |index: usize| self.shown(index.into()).index;
        let range = shown(range.start)..shown(range.end);
        let caret = range
            .is_empty()
            .then(|| {
                let row = self.row(Caret {
                    index: range.start,
                    upstream,
                })?;
                let x = self.x(row, range.start);
                Some(self.place(row, x, x))
            })
            .flatten();
        let limit = self.rows.last().map_or(0, |row| row.range.end);
        let range = range.start..range.end.min(limit);
        let selected = self.rows.iter().filter_map(move |row| {
            let start = range.start.max(row.range.start);
            let end = range.end.min(row.range.end);
            let line_break = !row.soft && range.end > row.range.end;
            if start > end || (start == end && !line_break) {
                return None;
            }
            let tail = if line_break {
                self.row_height / 4.
            } else {
                px(0.)
            };
            Some(self.place(row, self.x(row, start), self.x(row, end) + tail))
        });
        caret.into_iter().chain(selected)
    }

    fn locate(&self, document: &Document, row: &Row, x: Pixels) -> Caret {
        let index = if x <= px(0.) {
            row.range.start
        } else if x >= row.width {
            row.range.end
        } else {
            let raw = self.paragraphs.get(row.paragraph).map_or(0, |line| {
                row.paragraph_start + line.unwrapped_layout.closest_index_for_x(x + row.left)
            });
            self.mask
                .as_ref()
                .map_or(document.text(), |mask| &mask.text)
                .get(row.range.clone())
                .unwrap_or_default()
                .grapheme_indices(true)
                .map(|(i, glyph)| (row.range.start + i, row.range.start + i + glyph.len()))
                .take_while(|(start, _)| *start <= raw)
                .last()
                .map_or(row.range.start, |(start, end)| {
                    if x - self.x(row, start) < self.x(row, end) - x {
                        start
                    } else {
                        end
                    }
                })
        };
        Caret {
            index: document.snap(self.mask.as_ref().map_or(index, |mask| mask.real(index))),
            upstream: row.soft && index == row.range.end,
        }
    }

    pub fn hit(&self, document: &Document, position: Point<Pixels>) -> Caret {
        let local = position - self.viewport.origin + self.scroll;
        self.row_at(local.y)
            .map_or_else(Caret::default, |row| self.locate(document, row, local.x))
    }

    pub fn line_edge(&self, document: &Document, caret: Caret, forward: bool) -> Caret {
        let Some(row) = self.row(caret) else {
            return caret;
        };
        let index = if forward {
            row.range.end
        } else {
            row.range.start
        };
        Caret {
            index: document.snap(index),
            upstream: forward && row.soft,
        }
    }

    /// Move by a vertical distance toward column `x`, or to an edge of the text beyond it.
    pub fn step(&self, document: &Document, caret: Caret, by: Pixels, x: Pixels) -> Caret {
        let top = self.row(caret).map_or(px(0.), |row| row.top);
        let y = top + self.row_height / 2. + by;
        if y < px(0.) {
            return Caret::default();
        }
        if y >= self.height() {
            return document.text().len().into();
        }
        self.row_at(y)
            .map_or(caret, |row| self.locate(document, row, x))
    }

    fn paint_text(&self, window: &mut Window, cx: &mut App) {
        let first = self
            .rows
            .iter()
            .filter(|row| row.range.start == row.paragraph_start);
        for (line, row) in self.paragraphs.iter().zip(first) {
            let origin = self.viewport.origin - self.scroll + point(px(0.), row.top);
            let bottom = origin.y + line.size(self.row_height).height;
            if bottom < self.viewport.top() || origin.y > self.viewport.bottom() {
                continue;
            }
            let _ = line.paint(origin, self.row_height, TextAlign::Left, None, window, cx);
        }
    }

    fn paint(&self, editor: &Editor, highlight: Option<Hsla>, window: &mut Window, cx: &mut App) {
        let focused = editor.focus.is_focused(window) && editor.access != Access::Disabled;
        let ink = window.text_style().color;
        let selected = editor.document.selection();
        let mask = ContentMask {
            bounds: self.viewport,
        };
        let visible = |bounds: &Bounds<Pixels>| bounds.intersects(&self.viewport);
        window.with_content_mask(Some(mask), |window| {
            if focused && !selected.is_empty() {
                let color = highlight.unwrap_or_else(|| ink.opacity(0.18));
                for bounds in self.fragments(&selected, false).filter(visible) {
                    window.paint_quad(fill(bounds, color));
                }
            }
            self.paint_text(window, cx);
            if let Some(marked) = editor.document.marked() {
                for mut underline in self.fragments(&marked, false).filter(visible) {
                    underline.origin.y = underline.bottom() - px(1.);
                    underline.size.height = px(1.);
                    window.paint_quad(fill(underline, ink));
                }
            }
            if focused
                && selected.is_empty()
                && editor.caret_visible
                && editor.access == Access::Editable
            {
                for bounds in self.fragments(&selected, editor.upstream) {
                    window.paint_quad(fill(bounds, ink));
                }
            }
        });
    }
}

pub(super) fn canvas(editor: Entity<Editor>, look: Look) -> impl IntoElement {
    let model = editor.clone();
    let selection = look.selection;
    gpui::canvas(
        move |bounds, window, cx| Layout::shape(model.read(cx), bounds, &look, window),
        move |bounds, layout, window, cx| {
            let state = editor.read(cx);
            if state.access != Access::Disabled {
                window.handle_input(
                    &state.focus,
                    ElementInputHandler::new(bounds, editor.clone()),
                    cx,
                );
                pointer::capture_drag(&editor, window);
            }
            editor.update(cx, |state, cx| {
                layout.paint(state, selection, window, cx);
                state.layout = Some(layout);
                state.reveal = false;
            });
        },
    )
    .size_full()
}
