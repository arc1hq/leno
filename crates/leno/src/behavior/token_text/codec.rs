// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Piece, Token, TokenText};

const OPEN: &str = "[@";

fn escape(into: &mut String, text: &str, special: [char; 3]) {
    for c in text.chars() {
        if special.contains(&c) {
            into.push('\\');
        }
        into.push(c);
    }
}

/// The run of backslashes that ends `text`.
fn slashes(text: &str) -> &str {
    &text[text.trim_end_matches('\\').len()..]
}

/// Takes escaped text up to `end`. Stops at any other bare `special`, which
/// also keeps a text full of openings from being read over and over.
fn unescape(text: &str, special: [char; 3], end: char) -> Option<(String, &str)> {
    let mut taken = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => taken.push(chars.next()?),
            c if c == end => return Some((taken, chars.as_str())),
            c if special.contains(&c) => return None,
            c => taken.push(c),
        }
    }
    None
}

const IN_LABEL: [char; 3] = ['\\', '[', ']'];
const IN_VALUE: [char; 3] = ['\\', '(', ')'];

/// Reads `label](kind:value)` and returns the rest of the text.
fn token(text: &str) -> Option<(Token, &str)> {
    let (label, rest) = unescape(text, IN_LABEL, ']')?;
    let rest = rest.strip_prefix('(')?;
    let named = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let (kind, rest) = rest.split_at(rest.find(|c| !named(c))?);
    let rest = rest.strip_prefix(':').filter(|_| !kind.is_empty())?;
    let (value, rest) = unescape(rest, IN_VALUE, ')')?;
    Some((Token::new(kind, value, label), rest))
}

impl TokenText {
    /// Write it as plain text that [`TokenText::decode`] reads back, with each
    /// token as `[@label](kind:value)`. Text that looks like a token is escaped.
    /// A kind with other characters than letters, digits, `_` and `-` is written
    /// but reads back as text.
    pub fn encode(&self) -> String {
        let mut out = String::new();
        let mut pieces = self.pieces().peekable();
        while let Some(piece) = pieces.next() {
            match piece {
                Piece::Token(token) => {
                    out.push_str(OPEN);
                    escape(&mut out, &token.label, IN_LABEL);
                    out.push_str("](");
                    out.push_str(&token.kind);
                    out.push(':');
                    escape(&mut out, &token.value, IN_VALUE);
                    out.push(')');
                }
                Piece::Text(mut text) => {
                    while let Some((before, rest)) = text.split_once(OPEN) {
                        out.extend([before, slashes(before), "\\", OPEN]);
                        text = rest;
                    }
                    out.push_str(text);
                    if pieces.peek().is_some() {
                        out.push_str(slashes(text));
                    }
                }
            }
        }
        out
    }

    /// Read what [`TokenText::encode`] wrote. Anything that is not a well-formed
    /// token stays text.
    pub fn decode(text: &str) -> Self {
        let mut out = Self::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once(OPEN) {
            let run = slashes(before);
            out.push_text(&before[..before.len() - run.len() / 2 - run.len() % 2]);
            let read = run.len().is_multiple_of(2).then(|| token(after)).flatten();
            if let Some((token, after)) = read {
                out.push_token(token);
                rest = after;
            } else {
                out.push_text(OPEN);
                rest = after;
            }
        }
        out.push_text(rest);
        out
    }
}
