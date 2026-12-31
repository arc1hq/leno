# Typeahead

Move a menu or list highlight by typing a label prefix without filtering the rows.

## Search from the current row

Pass optional labels in display order. The first character searches after the current row and wraps. Further characters can retain the current match. Repeated characters try the full prefix before cycling.

```rust
use leno::{Ms, behavior::typeahead::Typeahead};

let labels = [Some("Labels"), None, Some("Links"), Some("Llama")];
let mut keys = Typeahead::default();
let first = keys.key('l', Ms(0), &labels, None);
assert_eq!(first, Some(0));
let doubled = keys.key('l', Ms(60), &labels, first);
assert_eq!(doubled, Some(3));
assert_eq!(keys.key('l', Ms(650), &labels, doubled), Some(0));
```

With only Labels and Links, a second L cycles to Links because neither label starts with “ll”. `Collection::labels` automatically excludes disabled rows from matching while keeping their indices.

## Choose how accents compare

The default folds case and many diacritics. Supply a normalizer when those distinctions matter. In this example, typing A skips a name that begins with Ä.

```rust
use leno::{Ms, behavior::typeahead::Typeahead};

let labels = [Some("Älmhult"), Some("Arvika")];
let mut keys = Typeahead::with_timeout(Ms(900));
let row = keys.key_with('a', Ms(10), &labels, None, str::to_lowercase);
assert_eq!(row, Some(1));
assert!(keys.running(Ms(909)));
assert!(!keys.running(Ms(910)));
```

The normalizer processes each typed character separately and each trimmed label as a whole. Keep the same rule during a session. Lowercasing alone preserves accents but does not handle every locale.

## Route keys once

Forward printable characters only. Leave shortcuts, editing and uncommitted composition with the host. Leading Space is ignored. While `running`, Space extends multiword names. A miss still extends the prefix, so preserve the previous highlight on `None`.

Let `Listbox` own the prefix when it handles typeahead. Reset standalone searches on close or context changes.

| API | Use |
| --- | --- |
| `Typeahead::default` | Start with a 500 ms timeout |
| `key`, `key_with` | Feed one character, time, labels and current position |
| `running` | Decide whether the next key continues a prefix |
| `reset` | Clear the prefix and repeat cycle immediately |
