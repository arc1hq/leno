# InlineEdit

Edit a draft in place with validation, optional autosave and focus recovery.

## Enter the editor

Use `Start::SelectAll` to edit the current label or `Start::Type` with the first printable character to replace it. Apply the returned selection after mounting.

```rust
use leno::behavior::inline_edit::{Focus, InlineEdit, Key};

let mut edit = InlineEdit::new();
let key = Key { key: "L", ..Key::default() };
let start = key.start(false).unwrap();
assert_eq!(edit.start("Draft", start, false), Some(Focus::CaretAtEnd));
assert_eq!(edit.base(), Some("Draft"));
assert_eq!(edit.draft(), Some("L"));
assert_eq!(edit.start("Draft", start, false), None);
```

Map Enter or F2 to select all with `Key::start`. Pass whether a shortcut modifier is held. While editing, `Key::input` leaves Shift+Enter to a multiline editor. Both helpers leave composition events, including key code 229, to the input method.

## Validate before leaving

Send the full draft on each edit. `on_if` supports validation, focus requests and removal. Unchanged values can finish without validation.

```rust
use leno::Ms;
use leno::behavior::inline_edit::{Effect, Focus, InlineEdit, Input, Reason};

let mut edit = InlineEdit::new();
edit.begin("Draft");
edit.on(Ms(1), Input::Type(" ".into()));

let blocked = edit.on_if(Ms(2), Input::Tab, |draft, reason| {
    assert_eq!(reason, Reason::Tab);
    !draft.trim().is_empty()
});
assert!(!blocked.finished);
assert_eq!(blocked.focus, Some(Focus::Input));
assert_eq!(edit.draft(), Some(" "));

edit.on(Ms(3), Input::Type("Links".into()));
let done = edit.on_if(Ms(4), Input::Tab, |_, _| true);
assert_eq!(done.effects, [Effect::Save("Links".into())]);
assert!(done.finished);
```

On rejection, retain the draft and announce the error. Tab advances only when `finished` is true. A veto on blur or pause keeps the draft without requesting focus. Blur attempts a commit by default. Use `Blur::Cancel` to discard or `Blur::Ignore` to keep editing.

## Save on a pause

For autosave, schedule `Input::Tick` at the absolute `Effect::Wake` deadline. Each edit replaces it. Saving updates the base and leaves the editor open.

```rust
use leno::Ms;
use leno::behavior::inline_edit::{Effect, InlineEdit, Input};

let mut edit = InlineEdit::new().saves_after(Ms(500));
edit.begin("Red");
let wake = edit.on(Ms(50), Input::Type("Rust".into()));
assert_eq!(wake, [Effect::Wake(Ms(550))]);
assert!(edit.on(Ms(549), Input::Tick).is_empty());
assert_eq!(edit.on(Ms(550), Input::Tick), [Effect::Save("Rust".into())]);
assert_eq!(edit.base(), Some("Rust"));
assert!(edit.editing());
assert!(edit.on(Ms(560), Input::Escape).is_empty());
```

Persist accepted strings on save. Handle failures and late responses in the host. Escape discards unsaved edits only.

## Restore focus safely

For `Focus::RestoreIfLost`, check where focus settled after removing the field. `Outcome::restore` prefers the connected origin, then a connected holder. If another control already has focus, leave it there.

| API | Use |
| --- | --- |
| `begin`, `start` | Start from existing text, or configure typed entry and disabled state |
| `editing`, `base`, `draft` | Render the active field and compare the working and accepted text |
| `on` | Process an input when the caller needs only effects |
| `on_if` | Validate changed text and inspect the entire outcome |
| `saves_after`, `due` | Configure and inspect the next save deadline |
| `on_blur` | Choose commit, cancel or ignore |
