//! Text where people, files or tags are tokens that select, move, delete and copy
//! as one piece. Each token is one of Rune's pills in a [`TextEdit`], so the
//! caret, undo, the clipboard, input methods and assistive technology take it as
//! its label.
//!
//! Bind the [`editor`] with [`crate::input`] and draw its tokens with [`look`].
//!
//! ```
//! use leno_rune::token_input::{self, Token, TokenText};
//!
//! let mut edit = token_input::editor(TokenText::decode("Ask [@Ada](person:1)"));
//! assert_eq!(edit.text, "Ask Ada");
//! token_input::replace(&mut edit, 0..3, "Thank");
//! let value = token_input::value(&edit);
//! assert_eq!(value.tokens().next(), Some((6, &Token::new("person", "1", "Ada"))));
//! ```

use std::ops::Range;

use leno::behavior::token_text::OBJECT;
pub use leno::behavior::token_text::{Piece, Token, TokenText};
use rune::{El, PillStyle, TextEdit};

#[cfg(test)]
mod tests;

/// An editor that holds `value`, with the caret at its end and no history. Marks
/// and lists of rich text stay off.
pub fn editor(value: impl Into<TokenText>) -> TextEdit {
    let mut edit = TextEdit::new("").rich().allow_marks([]).allow_blocks([]);
    write(&mut edit, &value.into());
    edit.clear_history();
    edit
}

fn write(edit: &mut TextEdit, value: &TokenText) {
    for piece in value.pieces() {
        match piece {
            Piece::Text(text) => edit.insert(text),
            Piece::Token(token) => edit.insert_pill(id(token), label(token)),
        }
    }
}

/// A pill without a label would be nothing at all.
fn label(token: &Token) -> &str {
    if token.label.is_empty() {
        &token.value
    } else {
        &token.label
    }
}

/// The id of the pill for a token, as `kind:value`.
pub fn id(token: &Token) -> String {
    format!("{}:{}", token.kind, token.value)
}

fn token(id: &str, label: &str) -> Token {
    let (kind, value) = id.split_once(':').unwrap_or(("", id));
    Token::new(kind, value, label)
}

/// The text and tokens of an editor.
pub fn value(edit: &TextEdit) -> TokenText {
    let mut value = TokenText::new();
    let mut from = 0;
    for (range, id) in edit.pills() {
        value.push_text(&edit.text[from..range.start]);
        value.push_token(token(id, &edit.text[range.clone()]));
        from = range.end;
    }
    value.push_text(&edit.text[from..]);
    value
}

/// Where a byte of the editor's text is in the text of [`value`].
pub fn offset(edit: &TextEdit, at: usize) -> usize {
    let mut moved = at;
    for (range, _) in edit.pills() {
        if range.end <= at {
            moved = moved - range.len() + OBJECT.len_utf8();
        }
    }
    moved
}

/// Where a byte of the text of [`value`] is in the editor's text.
fn place(edit: &TextEdit, at: usize) -> usize {
    let (mut real, mut shown) = (0, 0);
    for (range, _) in edit.pills() {
        let start = shown + range.start - real;
        if at <= start {
            break;
        }
        (real, shown) = (range.end, start + OBJECT.len_utf8());
    }
    real + at.saturating_sub(shown)
}

/// Replace a range of the text of [`value`] as one undo step. The caret goes after it.
pub fn replace(edit: &mut TextEdit, range: Range<usize>, with: impl Into<TokenText>) {
    let with = with.into();
    let (start, end) = (place(edit, range.start), place(edit, range.end));
    edit.break_history_group();
    edit.undo_group(|edit| {
        edit.set_selection(start, end);
        edit.insert("");
        write(edit, &with);
    });
    edit.break_history_group();
}

/// Draw each token of a `text_input` over `edit`.
pub fn look(element: El, edit: &TextEdit, style: impl Fn(&Token) -> PillStyle) -> El {
    let styles: Vec<_> = edit
        .pills()
        .map(|(range, id)| (id.to_owned(), style(&token(id, &edit.text[range]))))
        .collect();
    element.pill_style(move |id| {
        let found = styles.iter().find(|(known, _)| known == id);
        found.map_or_else(PillStyle::default, |(_, style)| *style)
    })
}
