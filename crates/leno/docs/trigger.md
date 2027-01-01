# Triggers

Find `@`, `/` or `#` before the caret, and replace it with what someone picks from a menu.

## Open suggestions while someone types

Keep one `Trigger` beside each text field. Report every edit with the text after it. `active` is the match to show suggestions for. Only edits by the user open one.

```rust
use leno::behavior::trigger::{Boundary, Edit, Rule, Trigger};

let mut trigger = Trigger::new([
    Rule::new("@"),
    Rule::new("/").boundary(Boundary::Start),
]);
let text = "Ask @ad";
let typed = Edit::between("Ask @a", text);
trigger.edited(&typed, text, Some(text.len()), true);

let active = trigger.active().unwrap();
assert_eq!((active.rule, active.query.as_str()), (0, "ad"));
assert_eq!(active.range, 4..7);
```

All offsets are bytes on character boundaries. Anchor the menu at `range.start`. If the field reports only its new text, `Edit::ending_at` finds the edit from the caret, and `Edit::between` guesses it without one.

When only the caret moves, call `moved`. Pass `None` as the caret while a range is selected. Skip both calls while an input method is composing, and report its text as one edit when it ends.

## Insert the choice

`choose` ends the match and returns the edit that replaces trigger and query. The text ends with one space, and the caret goes to `end`.

```rust
use leno::behavior::trigger::{Edit, Rule, Trigger};

let mut trigger = Trigger::new([Rule::new("@").words(3)]);
let mut text = "Ask @ad".to_owned();
trigger.edited(&Edit::between("Ask @a", &text), &text, Some(7), true);

let edit = trigger.choose(&text, "@Ada Lovelace").unwrap();
assert!(edit.apply(&mut text));
trigger.edited(&edit, &text, Some(edit.end()), false);
assert_eq!(text, "Ask @Ada Lovelace ");
assert!(trigger.active().is_none());
```

Report the edit like any other, as above. That also keeps the name that was just inserted from opening the menu again as typing goes on. For a token, call `pick` and pass its range to `TokenEditor` with `Input::Insert`.

## Dismiss and reopen

On Escape, call `dismiss`. The match stays closed through later edits, until its trigger is deleted or typed again. On blur, call `take` and ignore the result. A shortcut that asks for suggestions calls `open`, which also opens a dismissed match.

For a button that starts a mention, `insertion` returns what to type at the caret, with a space before it after a word. It returns `None` where the trigger cannot stand.

## Describe a trigger

| Rule | Default | Meaning |
| --- | --- | --- |
| `text` | | One or more characters, such as `@` or `[[`. Full-width forms from an input method match too. |
| `boundary` | `Word` | `Word` needs whitespace, an opening bracket or quote, or a token before it. `Start` and `Line` are for commands. `Anywhere` suits languages without spaces. |
| `words` | 1 | How many words a query may have. `usize::MAX` allows any number. |
| `max_chars` | 50 | The longest query. |
| `accepts` | letters, digits, `_`, `-`, `.` | Which characters a query may contain. Add `/` for paths. |

[`trigger_menu`](crate::pattern::trigger_menu) joins a trigger with the list it opens. Without it, keep focus in the field while the menu is open, and send arrow keys, Return and Tab to its list. Test typing, Backspace into a match, Escape, a paste and undo.
