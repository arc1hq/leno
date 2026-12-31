use gpui::SharedString;
use std::{collections::VecDeque, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Default)]
struct Snapshot {
    text: SharedString,
    anchor: usize,
    head: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    SingleLine,
    Multiline,
}

#[derive(Clone, Default)]
pub(super) struct Document {
    mode: Mode,
    value: Snapshot,
    composition: Option<(Snapshot, Range<usize>)>,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
}

pub(super) enum Replacement {
    Commit,
    Preedit(Option<Range<usize>>),
}

#[derive(Clone, Copy)]
pub(super) enum Distance {
    Character,
    Word,
    /// Without a layout this is the whole text. [`super::Editor`] resolves visual lines.
    Line,
    Document,
}

impl Mode {
    fn normalize(self, text: &str) -> SharedString {
        match self {
            Self::SingleLine => text
                .replace("\r\n", " ")
                .replace(['\r', '\n', '\t', '\u{2028}', '\u{2029}'], " "),
            Self::Multiline => text
                .replace("\r\n", "\n")
                .replace(['\r', '\u{2028}', '\u{2029}'], "\n"),
        }
        .into()
    }
}

fn byte_index(text: &str, mut units: usize, round_up: bool) -> usize {
    for (byte, ch) in text.char_indices() {
        if units < ch.len_utf16() {
            return if round_up && units > 0 {
                byte + ch.len_utf8()
            } else {
                byte
            };
        }
        units -= ch.len_utf16();
    }
    text.len()
}

fn bytes(text: &str, utf16: Range<usize>) -> Range<usize> {
    let start = byte_index(text, utf16.start, false);
    let end = if utf16.is_empty() {
        start
    } else {
        byte_index(text, utf16.end, true)
    };
    start..end
}

impl Document {
    pub fn new(text: &str, mode: Mode) -> Self {
        let text = mode.normalize(text);
        Self {
            mode,
            value: Snapshot {
                anchor: text.len(),
                head: text.len(),
                text,
            },
            ..Self::default()
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn is_multiline(&self) -> bool {
        self.mode == Mode::Multiline
    }

    pub fn committed(&self) -> &SharedString {
        self.composition
            .as_ref()
            .map_or(&self.value.text, |(saved, _)| &saved.text)
    }

    pub fn text(&self) -> &SharedString {
        &self.value.text
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.composition.as_ref().map(|(_, marked)| marked.clone())
    }

    pub fn bytes(&self, utf16: Range<usize>) -> Range<usize> {
        bytes(self.text(), utf16)
    }

    pub fn utf16(&self, bytes: Range<usize>) -> Range<usize> {
        let start = self.text()[..bytes.start].encode_utf16().count();
        start..start + self.text()[bytes].encode_utf16().count()
    }

    pub fn selection(&self) -> Range<usize> {
        let Snapshot { anchor, head, .. } = self.value;
        anchor.min(head)..anchor.max(head)
    }

    pub fn head(&self) -> usize {
        self.value.head
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.value.anchor = range.start;
        self.value.head = range.end;
    }

    pub fn move_to(&mut self, byte: usize, extend: bool) {
        if !extend {
            self.value.anchor = byte;
        }
        self.value.head = byte;
    }

    /// The nearest character boundary at or before `byte`.
    pub fn snap(&self, byte: usize) -> usize {
        let text = self.text();
        let mut near = (0..=byte.min(text.len())).rev();
        near.find(|at| text.is_char_boundary(*at)).unwrap_or(0)
    }

    pub fn paragraph_at(&self, byte: usize) -> Range<usize> {
        let (before, after) = self.text().split_at(byte);
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        start..after.find('\n').map_or(self.text().len(), |i| byte + i)
    }

    pub fn word_at(&self, byte: usize) -> Range<usize> {
        let paragraph = self.paragraph_at(byte);
        let text = &self.text()[paragraph.clone()];
        text.split_word_bound_indices()
            .map(|(i, word)| paragraph.start + i..paragraph.start + i + word.len())
            .find(|word| byte < word.end || word.end == paragraph.end)
            .unwrap_or(byte..byte)
    }

    pub fn target(&self, forward: bool, distance: Distance) -> usize {
        let text = self.text();
        let head = self.head();
        let mut words = text.unicode_word_indices();
        match (distance, forward) {
            (Distance::Line | Distance::Document, true) => text.len(),
            (Distance::Line | Distance::Document, false) => 0,
            (Distance::Word, true) => words
                .find_map(|(i, word)| (i + word.len() > head).then_some(i + word.len()))
                .unwrap_or(text.len()),
            (Distance::Word, false) => words.rev().find(|(i, _)| *i < head).map_or(0, |w| w.0),
            (Distance::Character, true) => text
                .grapheme_indices(true)
                .find(|(i, _)| *i > head)
                .map_or(text.len(), |g| g.0),
            (Distance::Character, false) => text
                .grapheme_indices(true)
                .rev()
                .find(|(i, _)| *i < head)
                .map_or(0, |g| g.0),
        }
    }

    pub fn replace(&mut self, range: Option<Range<usize>>, input: &str, replacement: Replacement) {
        let range = range
            .or_else(|| self.marked())
            .unwrap_or_else(|| self.selection());
        let before = self
            .composition
            .take()
            .map_or_else(|| self.value.clone(), |(saved, _)| saved);
        let inserted = self.mode.normalize(input);
        let mut text = self.text().to_string();
        text.replace_range(range.clone(), &inserted);
        self.value.text = text.into();
        let end = range.start + inserted.len();
        self.move_to(end, false);
        if let Replacement::Preedit(relative) = replacement
            && !inserted.is_empty()
        {
            if let Some(relative) = relative {
                let selection = bytes(&inserted, relative);
                self.select(range.start + selection.start..range.start + selection.end);
            }
            self.composition = Some((before, range.start..end));
        } else {
            self.record(before);
        }
    }

    pub fn commit(&mut self) {
        if let Some((saved, _)) = self.composition.take() {
            self.record(saved);
        }
    }

    /// Drop a composition and return to the value from before it.
    pub fn cancel(&mut self) {
        if let Some((saved, _)) = self.composition.take() {
            self.value = saved;
        }
    }

    fn record(&mut self, previous: Snapshot) {
        const MAX_EDITS: usize = 100;
        const MAX_BYTES: usize = 2 * 1024 * 1024;
        if previous.text == self.value.text {
            return;
        }
        self.redo.clear();
        self.undo.push_back(previous);
        let mut bytes = self
            .undo
            .iter()
            .map(|entry| entry.text.len())
            .sum::<usize>();
        while self.undo.len() > 1 && (self.undo.len() > MAX_EDITS || bytes > MAX_BYTES) {
            if let Some(entry) = self.undo.pop_front() {
                bytes -= entry.text.len();
            }
        }
    }

    pub fn undo(&mut self, redo: bool) {
        if redo {
            if let Some(next) = self.redo.pop() {
                self.undo
                    .push_back(std::mem::replace(&mut self.value, next));
            }
        } else if let Some(previous) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.value, previous));
        }
    }
}
