// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/token-text.md")]

mod codec;
mod editor;
#[cfg(test)]
mod tests;

pub use super::grid::Way;
pub use super::trigger::{Edit, OBJECT};
pub use editor::{Change, Deletion, Input, Reason, Selection, TokenEditor};
use std::ops::Range;

/// A person, file or command that stands in the text as one piece. Two tokens
/// are equal when they stand for the same thing, whatever their ids.
#[derive(Clone, Debug, Default)]
pub struct Token {
    /// Such as `mention` or `file`. Letters, digits, `_` and `-`.
    pub kind: String,
    /// The id of what it stands for.
    pub value: String,
    /// What it shows and how it is read aloud.
    pub label: String,
    id: u64,
}

impl Token {
    pub fn new(
        kind: impl Into<String>,
        value: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        Self {
            kind: kind.into(),
            value: value.into(),
            label: label.into(),
            id: 0,
        }
    }

    /// Identifies this token among the others of its editor, also after it moves
    /// or comes back with undo. Zero until an editor holds it.
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl PartialEq for Token {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.value == other.value && self.label == other.label
    }
}

impl Eq for Token {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Text(&'a str),
    Token(&'a Token),
}

/// Text with tokens in it. Each token is one [`OBJECT`] in [`TokenText::text`],
/// so no offset on a character boundary can split it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TokenText {
    text: String,
    tokens: Vec<Token>,
}

impl From<&str> for TokenText {
    /// Plain text. Object characters in it are dropped.
    fn from(text: &str) -> Self {
        Self {
            text: text.replace(OBJECT, ""),
            tokens: Vec::new(),
        }
    }
}

impl From<Token> for TokenText {
    fn from(token: Token) -> Self {
        Self {
            text: OBJECT.into(),
            tokens: vec![token],
        }
    }
}

impl TokenText {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_text(&mut self, text: &str) {
        self.text.extend(text.chars().filter(|c| *c != OBJECT));
    }

    pub fn push_token(&mut self, token: Token) {
        self.text.push(OBJECT);
        self.tokens.push(token);
    }

    /// The text with an [`OBJECT`] for each token. Every offset counts bytes of it.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The tokens in order, each with the offset it starts at.
    pub fn tokens(&self) -> impl Iterator<Item = (usize, &Token)> {
        let places = self.text.match_indices(OBJECT).map(|(at, _)| at);
        places.zip(&self.tokens)
    }

    /// The text and tokens in order, to draw them or write them another way.
    pub fn pieces(&self) -> impl Iterator<Item = Piece<'_>> {
        let texts = self.text.split(OBJECT).enumerate();
        texts.flat_map(|(index, text)| {
            let text = (!text.is_empty()).then_some(Piece::Text(text));
            let token = self.tokens.get(index).map(Piece::Token);
            text.into_iter().chain(token)
        })
    }

    /// As people read it: each token as its label.
    pub fn label(&self) -> String {
        let pieces = self.pieces().map(|piece| match piece {
            Piece::Text(text) => text,
            Piece::Token(token) => &token.label,
        });
        pieces.collect()
    }

    /// The token that starts at `offset`.
    pub fn token_at(&self, offset: usize) -> Option<&Token> {
        self.tokens()
            .find_map(|(at, token)| (at == offset).then_some(token))
    }

    /// Where the token with this id stands.
    pub fn range_of(&self, id: u64) -> Option<Range<usize>> {
        self.tokens()
            .find_map(|(at, token)| (token.id == id).then(|| at..at + OBJECT.len_utf8()))
    }

    /// The tokens that a range covers.
    pub fn tokens_in(&self, range: Range<usize>) -> &[Token] {
        let Range { start, end } = self.cover(range);
        &self.tokens[self.tokens_before(start)..self.tokens_before(end)]
    }

    fn tokens_before(&self, offset: usize) -> usize {
        self.text[..offset].matches(OBJECT).count()
    }

    /// The nearest character boundary at or before `offset`.
    pub fn snap(&self, offset: usize) -> usize {
        let mut near = (0..=offset.min(self.text.len())).rev();
        near.find(|at| self.text.is_char_boundary(*at)).unwrap_or(0)
    }

    /// The range with whole characters and tokens at both ends.
    fn cover(&self, range: Range<usize>) -> Range<usize> {
        let start = self.snap(range.start);
        let mut ends = range.end.min(self.text.len())..=self.text.len();
        let end = ends.find(|at| self.text.is_char_boundary(*at));
        start..end.unwrap_or(start).max(start)
    }

    #[must_use]
    pub fn slice(&self, range: Range<usize>) -> Self {
        let range = self.cover(range);
        Self {
            tokens: self.tokens_in(range.clone()).to_vec(),
            text: self.text[range].to_owned(),
        }
    }

    /// Replace a range. A token that the range touches goes as a whole.
    pub fn replace(&mut self, range: Range<usize>, with: Self) -> Edit {
        let range = self.cover(range);
        let tokens = self.tokens_before(range.start)..self.tokens_before(range.end);
        self.tokens.splice(tokens, with.tokens);
        self.text.replace_range(range.clone(), &with.text);
        Edit {
            range,
            text: with.text,
        }
    }

    /// Where a word motion from `offset` ends: past spaces, then past the word.
    /// A token is a word of its own.
    pub fn word(&self, offset: usize, way: Way) -> usize {
        let from = self.snap(offset);
        let mut ahead = self.text[from..].chars();
        let mut back = self.text[..from].chars().rev();
        let chars: &mut dyn Iterator<Item = char> = match way {
            Way::Ahead => &mut ahead,
            Way::Back => &mut back,
        };
        let mut passed = 0;
        let mut in_word = false;
        for c in chars {
            let ends = if c == '\n' || c == OBJECT {
                passed > 0
            } else {
                in_word && c.is_whitespace()
            };
            if ends {
                break;
            }
            passed += c.len_utf8();
            if c == '\n' || c == OBJECT {
                break;
            }
            in_word |= !c.is_whitespace();
        }
        match way {
            Way::Ahead => from + passed,
            Way::Back => from - passed,
        }
    }

    /// Where a motion to the edge of the line ends. At the edge, it passes the
    /// line break.
    pub fn line(&self, offset: usize, way: Way) -> usize {
        let from = self.snap(offset);
        match way {
            Way::Back => match self.text[..from].rfind('\n') {
                Some(at) if at + 1 == from => at,
                Some(at) => at + 1,
                None => 0,
            },
            Way::Ahead => match self.text[from..].find('\n') {
                Some(0) => from + 1,
                Some(by) => from + by,
                None => self.text.len(),
            },
        }
    }

    /// Whether both hold the same text and the very same tokens.
    fn is_same(&self, other: &Self) -> bool {
        self == other
            && self
                .tokens
                .iter()
                .zip(&other.tokens)
                .all(|(a, b)| a.id == b.id)
    }

    fn remove(&mut self, id: u64) -> Option<Range<usize>> {
        let range = self.range_of(id)?;
        self.replace(range.clone(), Self::new());
        Some(range)
    }
}
