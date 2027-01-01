# Composer

Decide whether a message may be sent, and what the button beside it does.

## Ask before sending

Describe the message as it is now. Ask on every attempt, because the answer changes while files upload.

```rust
use leno::pattern::composer::{Draft, Refusal, Upload};

let mut draft = Draft { text: "See the plan", files: &[Upload::Running], ..Draft::default() };
assert_eq!(draft.check(), Err(Refusal::Uploading));
assert_eq!(Refusal::Uploading.explain(), Some("Wait for the files to upload"));

draft.files = &[Upload::Done];
assert_eq!(draft.check(), Ok(()));
```

Blank text counts as nothing. A file alone is a message. [Tokens](crate::behavior::token_text) count as text.

Clear the text only after the app accepts the message, and keep focus in the text.

## One button sends and stops

While the app answers, the same button stops the answer. `press` takes the number of clicks in a row at one spot, so that a double click does not send a message and stop its answer at once.

```rust
use leno::pattern::composer::{Draft, Press};

let mut draft = Draft { text: "Hello", ..Draft::default() };
assert_eq!(draft.press(1), Some(Press::Send));

draft.answering = true;
assert_eq!(draft.press(2), None);
assert_eq!(draft.press(1), Some(Press::Stop));
```

| API | Meaning |
| --- | --- |
| `Draft::check` | Whether the message may be sent, or why not. |
| `Draft::press` | What the button does when pressed. |
| `Refusal::explain` | An English sentence, unless the reason is plain to see. Match on `Refusal` to translate. |

The text editor decides what Enter means. Leave Enter to the input method while it composes, and ignore the repeats of a key that is held.
