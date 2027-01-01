# Handle

Share one popup across triggers while pairing each trigger key with a content payload.

Reach for this when several triggers open one panel of your own, such as an inspector beside a list of files.

## Reuse one inspector

Register each key and payload with `Handle<T, P>`. Opening a different key switches content without closing the panel.

```rust
use leno::{Handle, Reason};

let mut details = Handle::new();
details.register("files", "Project files");
details.register("notes", "Team notes");

details.open("files", Reason::TriggerPress);
let update = details.open("notes", Reason::TriggerPress).unwrap();
assert!(update.switch);
assert_eq!(details.active(), Some(&"notes"));
assert_eq!(details.payload(), Some(&"Team notes"));

details.close(Reason::EscapeKey);
assert!(!details.is_open());
assert_eq!(details.payload(), Some(&"Team notes"));
```

Closing retains the last key and payload for exit animations. Check `is_open()` before accepting input.

## Review a proposed change

Use `ask_open` or `ask_close` when the owner can reject a change, such as leaving an unsaved inspector. Dropping a proposal preserves current state.

```rust
use leno::{Handle, Reason};

let mut inspector = Handle::new();
assert!(inspector.ask_open(7, Reason::Imperative).is_none());
inspector.register(7, "Draft");
let request = inspector.ask_open(7, Reason::Imperative).unwrap();
assert!(!inspector.is_open());
inspector.apply(request);

assert!(inspector.ask_close(Reason::OutsidePress).is_some());
assert!(inspector.is_open());
assert!(inspector.open_with(7, "Saved", Reason::Imperative).is_none());
assert_eq!(inspector.payload(), Some(&"Saved"));
```

## Manage trigger lifetimes

`open_with` updates the payload even when the same trigger is already open. Refresh content when the data changes. Use `PopupController` for dynamic registration and removal, timed hover or focus effects.

| API | Role |
| --- | --- |
| `register`, `payload_of` | Insert or replace data and look it up by key. |
| `open`, `close` | Apply the change immediately and return it when state changes. |
| `open_with` | Register a payload and attempt to open from that key. |
| `ask_open`, `ask_close`, `apply` | Separate a proposed change from its acceptance. |
| `popup()` | Inspect the underlying popup for the last reason or active trigger. |
