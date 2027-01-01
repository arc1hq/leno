use super::{Access, Editor, document::Document, pointer};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, ElementInputHandler, Entity, Hsla,
    IntoElement, Pixels, Point, SharedString, Size, Styled, TextAlign, TextRun, TextStyle, Window,
    WrappedLine, fill, point, px, size,
};
use leno::behavior::token_text::{OBJECT, Token};
use std::{ops::Range, rc::Rc};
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

/// Keeps a token on one line where it fits.
const SPACE: char = '\u{a0}';

/// A piece of text that is drawn as something else and as a whole.
struct Span {
    real: Range<usize>,
    shown: Range<usize>,
}

/// What is drawn when it differs from the text: a bullet for each hidden
/// character, or the label of each token.
pub(super) struct Drawn {
    text: SharedString,
    spans: Vec<Span>,
}

impl Drawn {
    /// One bullet for each character of hidden text.
    pub fn masked(text: &str) -> Self {
        let wide = BULLET.len_utf8();
        let spans = text.grapheme_indices(true).enumerate();
        let spans: Vec<_> = spans
            .map(|(at, (start, glyph))| Span {
                real: start..start + glyph.len(),
                shown: at * wide..(at + 1) * wide,
            })
            .collect();
        Self {
            text: String::from(BULLET).repeat(spans.len()).into(),
            spans,
        }
    }

    /// The label of each token, with `room` in spaces before and after it.
    fn labels<'a>(
        text: &str,
        tokens: impl Iterator<Item = (usize, &'a Token)>,
        room: impl Fn(usize) -> [usize; 2],
    ) -> Self {
        let mut shown = String::new();
        let mut spans: Vec<Span> = Vec::new();
        let mut from = 0;
        for (index, (at, token)) in tokens.enumerate() {
            shown.push_str(&text[from..at]);
            from = at + OBJECT.len_utf8();
            let start = shown.len();
            let [before, after] = room(index);
            shown.extend(std::iter::repeat_n(SPACE, before));
            let label = token.label.chars();
            shown.extend(label.map(|c| if c.is_whitespace() { SPACE } else { c }));
            shown.extend(std::iter::repeat_n(SPACE, after));
            spans.push(Span {
                real: at..from,
                shown: start..shown.len(),
            });
        }
        shown.push_str(&text[from..]);
        Self {
            text: shown.into(),
            spans,
        }
    }

    pub fn into_text(self) -> SharedString {
        self.text
    }

    /// Bullets of the same UTF-16 length, which keeps an input method's offsets valid.
    pub fn units(text: &str) -> String {
        String::from(BULLET).repeat(text.encode_utf16().count())
    }

    fn shown(&self, index: usize) -> usize {
        let next = self.spans.partition_point(|span| span.real.start < index);
        match next.checked_sub(1).and_then(|at| self.spans.get(at)) {
            Some(span) if index < span.real.end => span.shown.start,
            Some(span) => span.shown.end + (index - span.real.end),
            None => index,
        }
    }

    /// Inside a span this is its end, or its start if not `up`.
    fn real(&self, shown: usize, up: bool) -> usize {
        let next = self.spans.partition_point(|span| span.shown.start < shown);
        match next.checked_sub(1).and_then(|at| self.spans.get(at)) {
            Some(span) if shown < span.shown.end && up => span.real.end,
            Some(span) if shown < span.shown.end => span.real.start,
            Some(span) => span.real.end + (shown - span.shown.end),
            None => shown,
        }
    }

    fn whole(&self, shown: usize) -> Option<Range<usize>> {
        let next = self.spans.partition_point(|span| span.shown.start <= shown);
        let span = self.spans.get(next.checked_sub(1)?)?;
        span.shown.contains(&shown).then(|| span.shown.clone())
    }
}

/// How a token looks: its label on a filled box.
pub struct TokenFace {
    pub ink: Hsla,
    pub fill: Hsla,
    pub radius: Pixels,
    /// The height of the box, up to the height of the line.
    pub height: Pixels,
    /// The least space beside the label, in steps of a space character.
    pub padding: Pixels,
    /// Drawn before the label, in a square of this size.
    pub icon: Option<(Pixels, AnyElement)>,
}

pub(super) type Faces = Rc<dyn Fn(&Token) -> TokenFace>;

/// The box of a token.
struct Chip {
    real: Range<usize>,
    fill: Hsla,
    radius: Pixels,
    height: Pixels,
}

/// The token an icon belongs to, its inset, its size and itself.
type Icon = (Range<usize>, Pixels, Pixels, AnyElement);

/// How a field presents its text.
#[derive(Clone)]
pub(super) struct Look {
    pub hint: SharedString,
    pub placeholder: Option<Hsla>,
    pub selection: Option<Hsla>,
    pub faces: Option<Faces>,
}

pub(super) struct Layout {
    paragraphs: Vec<WrappedLine>,
    rows: Vec<Row>,
    drawn: Option<Drawn>,
    chips: Vec<Chip>,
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

/// The width of the space that pads a token.
fn space(window: &Window, style: &TextStyle, font_size: Pixels) -> Pixels {
    let text = window.text_system();
    let font = text.resolve_font(&style.font());
    let width = text.advance(font, font_size, SPACE).map(|size| size.width);
    width
        .ok()
        .filter(|width| *width > px(0.))
        .unwrap_or(font_size / 4.)
}

/// What stands in for the text, and the look of its tokens.
#[derive(Default)]
struct Dress {
    drawn: Option<Drawn>,
    inks: Vec<Hsla>,
    chips: Vec<Chip>,
    icons: Vec<Icon>,
}

impl Dress {
    fn of(
        editor: &Editor,
        look: &Look,
        style: &TextStyle,
        font_size: Pixels,
        window: &Window,
    ) -> Self {
        let value = &editor.document;
        let mut dress = Self::default();
        if editor.is_masked() {
            dress.drawn = Some(Drawn::masked(value.text()));
            return dress;
        }
        if value.tokens().next().is_none() {
            return dress;
        }
        let space = space(window, style, font_size);
        let spaces = |width: Pixels| {
            let wide = std::iter::successors(Some(px(0.)), |wide| Some(*wide + space));
            wide.take(99)
                .take_while(|wide| *wide + px(0.01) < width)
                .count()
        };
        let mut rooms = Vec::new();
        for (at, token) in value.tokens() {
            let Some(face) = &look.faces else {
                break;
            };
            let face = face(token);
            let real = at..at + OBJECT.len_utf8();
            let lead = face
                .icon
                .as_ref()
                .map_or(px(0.), |(side, _)| *side + face.padding / 2.);
            rooms.push([spaces(face.padding + lead), spaces(face.padding)]);
            dress.inks.push(face.ink);
            dress.chips.push(Chip {
                real: real.clone(),
                fill: face.fill,
                radius: face.radius,
                height: face.height,
            });
            if let Some((side, icon)) = face.icon {
                dress.icons.push((real, face.padding, side, icon));
            }
        }
        let room = |at: usize| rooms.get(at).copied().unwrap_or_default();
        dress.drawn = Some(Drawn::labels(value.text(), value.tokens(), room));
        dress
    }
}

impl Layout {
    fn shape(
        editor: &Editor,
        bounds: Bounds<Pixels>,
        look: &Look,
        style: &TextStyle,
        window: &Window,
    ) -> (Self, Vec<Icon>) {
        let value = &editor.document;
        let multiline = value.is_multiline();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let Dress {
            drawn,
            inks,
            chips,
            icons,
        } = Dress::of(editor, look, style, font_size, window);
        let (text, color) = if value.text().is_empty() {
            (
                look.hint.clone(),
                look.placeholder
                    .unwrap_or_else(|| style.color.opacity(0.55)),
            )
        } else {
            let text = drawn.as_ref().map_or(value.text(), |drawn| &drawn.text);
            (text.clone(), style.color)
        };
        let run = |len: usize, color: Hsla| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let mut runs = Vec::new();
        let mut from = 0;
        for (span, ink) in drawn.iter().flat_map(|drawn| &drawn.spans).zip(inks) {
            runs.push(run(span.shown.start - from, color));
            runs.push(run(span.shown.len(), ink));
            from = span.shown.end;
        }
        runs.push(run(text.len() - from, color));
        runs.retain(|run| run.len > 0);
        let width = (bounds.size.width - px(1.)).max(px(0.));
        let paragraphs: Vec<_> = window
            .text_system()
            .shape_text(text, font_size, &runs, multiline.then_some(width), None)
            .map_or_else(|_| Vec::new(), |lines| lines.into_iter().collect());
        let row_height = if multiline {
            style.line_height_in_pixels(window.rem_size())
        } else {
            bounds.size.height
        };
        let focused = editor.focus.is_focused(window);
        let previous = editor.layout.as_ref();
        let reveal = editor.reveal || !previous.is_some_and(|layout| layout.focused);
        let mut layout = Self {
            rows: rows(&paragraphs, row_height),
            paragraphs,
            drawn,
            chips,
            focused,
            row_height,
            viewport: bounds,
            scroll: previous.map_or_else(Point::default, |layout| layout.scroll),
        };
        if multiline {
            layout.scroll.x = px(0.);
            if focused
                && reveal
                && let Some(row) = layout.row(layout.shown(editor.caret()))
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
        (layout, icons)
    }

    fn shown(&self, caret: Caret) -> Caret {
        Caret {
            index: self
                .drawn
                .as_ref()
                .map_or(caret.index, |drawn| drawn.shown(caret.index)),
            ..caret
        }
    }

    /// The place in the text of a byte as drawn. `up` chooses the end of a token
    /// that it is inside.
    fn real(&self, document: &Document, shown: usize, up: bool) -> usize {
        let drawn = self.drawn.as_ref();
        document.snap(drawn.map_or(shown, |drawn| drawn.real(shown, up)))
    }

    /// The token under a point.
    pub fn token_at(&self, position: Point<Pixels>) -> Option<Range<usize>> {
        let under = |real: &Range<usize>| {
            self.fragments(real, false)
                .any(|bounds| bounds.contains(&position))
        };
        let spans = self.drawn.iter().flat_map(|drawn| &drawn.spans);
        spans.map(|span| span.real.clone()).find(under)
    }

    /// Clamp and apply a vertical offset. Returns whether it moved.
    pub fn scroll_to(&mut self, y: Pixels) -> bool {
        let y = y.min(self.height() - self.viewport.size.height).max(px(0.));
        let moved = y != self.scroll.y;
        self.scroll.y = y;
        moved
    }

    /// The height of text that is `width` wide.
    pub fn measure(
        editor: &Editor,
        width: Pixels,
        look: &Look,
        style: &TextStyle,
        window: &Window,
    ) -> Pixels {
        let bounds = Bounds::new(Point::default(), size(width, px(0.)));
        Self::shape(editor, bounds, look, style, window).0.height()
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
        let caret = self.shown(caret);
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
        let (index, up) = if x <= px(0.) {
            (row.range.start, true)
        } else if x >= row.width {
            (row.range.end, false)
        } else {
            let raw = self.paragraphs.get(row.paragraph).map_or(0, |line| {
                row.paragraph_start + line.unwrapped_layout.closest_index_for_x(x + row.left)
            });
            let drawn = self.drawn.as_ref();
            let whole = drawn.and_then(|drawn| drawn.whole(raw));
            whole
                .map(|span| (span.start.max(row.range.start), span.end.min(row.range.end)))
                .or_else(|| {
                    drawn
                        .map_or(document.text(), |drawn| &drawn.text)
                        .get(row.range.clone())
                        .unwrap_or_default()
                        .grapheme_indices(true)
                        .map(|(i, glyph)| (row.range.start + i, row.range.start + i + glyph.len()))
                        .take_while(|(start, _)| *start <= raw)
                        .last()
                })
                .map_or((row.range.start, true), |(start, end)| {
                    if x - self.x(row, start) < self.x(row, end) - x {
                        (start, false)
                    } else {
                        (end, true)
                    }
                })
        };
        self.at(document, row, index, up)
    }

    /// The caret at a byte of `row` as drawn.
    fn at(&self, document: &Document, row: &Row, shown: usize, up: bool) -> Caret {
        let caret = Caret::from(self.real(document, shown, up));
        Caret {
            upstream: row.soft && self.shown(caret).index == row.range.end,
            ..caret
        }
    }

    pub fn hit(&self, document: &Document, position: Point<Pixels>) -> Caret {
        let local = position - self.viewport.origin + self.scroll;
        self.row_at(local.y)
            .map_or_else(Caret::default, |row| self.locate(document, row, local.x))
    }

    pub fn line_edge(&self, document: &Document, caret: Caret, forward: bool) -> Caret {
        let Some(row) = self.row(self.shown(caret)) else {
            return caret;
        };
        if forward {
            self.at(document, row, row.range.end, false)
        } else {
            self.real(document, row.range.start, true).into()
        }
    }

    /// Move by a vertical distance toward column `x`, or to an edge of the text beyond it.
    pub fn step(&self, document: &Document, caret: Caret, by: Pixels, x: Pixels) -> Caret {
        let from = self.row(self.shown(caret)).map_or(px(0.), |row| row.top);
        let y = from + self.row_height / 2. + by;
        if y < px(0.) {
            return Caret::default();
        }
        if y >= self.height() {
            return document.text().len().into();
        }
        let Some(row) = self.row_at(y) else {
            return caret;
        };
        let to = self.locate(document, row, x);
        // A token on both rows would hold the caret at the same end.
        let stuck = to.index == caret.index && row.top != from;
        let spans = self.drawn.iter().flat_map(|drawn| &drawn.spans);
        let mut spans = spans.map(|span| span.real.clone()).filter(|_| stuck);
        let past = if by > px(0.) {
            spans.find_map(|real| (real.start == caret.index).then_some(real.end))
        } else {
            spans.find_map(|real| (real.end == caret.index).then_some(real.start))
        };
        past.map_or(to, Caret::from)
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
            for chip in &self.chips {
                for bounds in self.fragments(&chip.real, false).filter(visible) {
                    let bounds = middle(bounds, bounds.size.width, chip.height);
                    window.paint_quad(fill(bounds, chip.fill).corner_radii(chip.radius));
                }
            }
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

/// A box of this size at the left of `row` and halfway down it.
fn middle(row: Bounds<Pixels>, width: Pixels, height: Pixels) -> Bounds<Pixels> {
    let height = height.min(row.size.height);
    let down = (row.size.height - height) / 2.;
    Bounds::new(row.origin + point(px(0.), down), size(width, height))
}

pub(super) fn canvas(editor: Entity<Editor>, look: Look) -> impl IntoElement {
    let model = editor.clone();
    let selection = look.selection;
    gpui::canvas(
        move |bounds, window, cx| {
            let (layout, icons) =
                Layout::shape(model.read(cx), bounds, &look, &window.text_style(), window);
            let mut drawn = Vec::new();
            for (real, inset, side, mut icon) in icons {
                let Some(row) = layout.fragments(&real, false).next() else {
                    continue;
                };
                if row.intersects(&bounds) {
                    let at = middle(row, side, side).origin + point(inset, px(0.));
                    let room = Size::new(side, side).map(AvailableSpace::Definite);
                    icon.prepaint_as_root(at, room, window, cx);
                    drawn.push(icon);
                }
            }
            // Before the paint, for a list that floats at the caret in this frame.
            model.update(cx, |state, _| {
                state.layout = Some(layout);
                state.reveal = false;
            });
            drawn
        },
        move |bounds, icons, window, cx| {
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
                if let Some(layout) = state.layout.take() {
                    layout.paint(state, selection, window, cx);
                    state.layout = Some(layout);
                }
            });
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for mut icon in icons {
                    icon.paint(window, cx);
                }
            });
        },
    )
    .size_full()
}
