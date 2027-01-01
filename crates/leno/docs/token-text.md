# Text with tokens

Mix people, files or commands into text, and edit each of them as one piece.

## Build a value

Each token is a single object character in `text`. An offset on a character boundary can therefore never fall inside one, and everything that reads plain text also works here. That includes your text layout and `Trigger`.

```rust
use leno::behavior::token_text::{Piece, Token, TokenText};

let mut value = TokenText::from("Ask ");
value.push_token(Token::new("mention", "u42", "@Ada"));
value.push_text(" today");

assert_eq!(value.text(), "Ask \u{fffc} today");
assert_eq!(value.label(), "Ask @Ada today");
assert!(matches!(value.pieces().nth(1), Some(Piece::Token(token)) if token.value == "u42"));
```

Draw the `pieces` and use each token’s `label` as its text and its name for screen readers. Keep icons, previews and loading states in the app, under the token’s `value` or `id`.

## Edit it

`TokenEditor` holds the value, the selection, a composition and the history. It returns what changed.

```rust
use leno::Ms;
use leno::behavior::token_text::{Input, Selection, Token, TokenEditor};

let mut editor = TokenEditor::new("Ask @ad");
let token = Token::new("mention", "u42", "@Ada");
let change = editor.on(Input::Insert { range: 4..7, token }, Ms(0)).unwrap();
assert_eq!(change.added[0].label, "@Ada");
assert_eq!(editor.value().label(), "Ask @Ada ");

editor.on(Input::Delete { to: 7 }, Ms(50));
let change = editor.on(Input::Delete { to: 4 }, Ms(90)).unwrap();
assert_eq!(change.removed[0].label, "@Ada");

editor.on(Input::Undo, Ms(200));
assert_eq!(editor.value().label(), "Ask @Ada");
assert_eq!(editor.selection(), Selection::caret(7));
```

- The host measures text, so it finds the next character, visual line and point. Pass the offset to `Select` or `Delete`. An object character is a character of its own in Unicode segmentation. For words, use `TokenText::word`, because most word breakers jump over tokens.
- `Delete` removes the selection if there is one. With `Deletion::SelectFirst`, the first Backspace next to a token selects it.
- Typing is undone word by word. A token, a paste and a composition are steps of their own.
- Announce `added` and `removed` tokens by their labels. Use `on_if` to let the app refuse an edit.
- While an input method is composing, send `Compose`, then `Type` or `Commit`. Send `Commit` yourself before a click or shortcut that edits the text.

## Follow a trigger

Report each change to a `Trigger`. The offsets are the same.

```rust
use leno::Ms;
use leno::behavior::token_text::{Input, Token, TokenEditor};
use leno::behavior::trigger::{Rule, Trigger};

let mut editor = TokenEditor::new("Ask ");
let mut mentions = Trigger::new([Rule::new("@")]);
let mut send = |input, mentions: &mut Trigger| {
    if let Some(change) = editor.on(input, Ms(0)) {
        let text = editor.value().text();
        mentions.edited(&change.edit, text, editor.caret(), change.reason.by_user());
    }
    editor.value().label()
};
send(Input::Type("@ad"), &mut mentions);
assert_eq!(mentions.active().unwrap().query, "ad");

let range = mentions.take().unwrap().range;
let token = Token::new("mention", "u42", "@Ada");
assert_eq!(send(Input::Insert { range, token }, &mut mentions), "Ask @Ada ");
assert!(mentions.active().is_none());
```

## Copy, save and send

`encode` writes plain text with each token as `[@label](kind:value)`, and `decode` reads it back. Text that only looks like a token is escaped, so every value survives the trip.

```rust
use leno::behavior::token_text::{Token, TokenText};

let value = TokenText::from(Token::new("file", "src/main.rs", "main.rs"));
assert_eq!(value.encode(), "[@main.rs](file:src/main.rs)");
assert_eq!(TokenText::decode(&value.encode()), value);
```

To copy, put `label` of `TokenEditor::selected` on the clipboard as text and `encode` beside it if the platform has room for a private format. To paste, send `Input::Paste` with the decoded value, or with `TokenText::from` for other text. A pasted token gets an `id` of its own. For another format, write the `pieces` and read with `push_text` and `push_token`.

## Load a file

Insert the token at once and remember its `id`. Call `update` when the file is ready or `forget` if it failed. Both also rewrite the history, so undo never shows a token that is still loading.
