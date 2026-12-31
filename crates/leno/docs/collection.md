# Collection

Index rows by stable key for keyboard navigation and label matching.

## Keep positions aligned

Include disabled rows to preserve visible positions. Their `labels()` entries are `None`, so typeahead skips them.

```rust
use leno::behavior::collection::{Collection, Item};

let rows: Collection<_> = [
    Item::new(42).label("Links"),
    Item::new(17).label("Settings").enabled(false),
    Item::new(56).label(String::from("Work")),
].into_iter().collect();

assert_eq!(rows.labels(), [Some("Links"), None, Some("Work")]);
assert_eq!(rows.position(&17), Some(1));
assert_eq!(rows.reaches(&17), None);
assert_eq!(rows.key(2), Some(&56));
```

Key lookup stops at the first match. Use unique keys and give icon-only items both a search label and an accessible name. Enabled rows without labels still receive arrow navigation.

## Jump between sections

Each nonempty call to `group` records a start index. A section can start with a disabled row. Its first reachable row then becomes the destination for a group jump.

```rust
use leno::behavior::collection::{Collection, Item};
use leno::behavior::roving::{Nav, Rove, step};

let rows = Collection::new()
    .group([Item::new("recent")])
    .group([])
    .group([Item::new("locked").enabled(false), Item::new("shared")]);

assert_eq!(rows.groups(), &[0, 1]);
assert!(rows.leads(2));
let next = step(&rows, Some(0), Nav::NextGroup, Rove::default());
assert_eq!(next, Some(2));
```

## Rebuild after filtering

Keep the highlighted key, rebuild in visible order and resolve the key again with `reaches`. If it is gone, let the listbox reconciliation policy choose a replacement. Headings and separators stay in the layout. Only option rows go in the collection.

| API | Use |
| --- | --- |
| `Item::new`, `label`, `enabled` | Describe one row with a borrowed or owned label |
| `items`, `key`, `position` | Translate between rows, positions and keys |
| `reachable`, `reaches`, `first`, `last` | Find enabled options. An empty or all-disabled list has no first or last destination |
| `groups`, `group_of`, `leads` | Inspect section boundaries and identify the first reachable row in a section |
