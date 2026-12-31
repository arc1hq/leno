# Filter

Filter grouped options and derive the visible rows, navigation order and next highlight.

## Hide empty groups

Share a group ID between each heading and its items. `show` returns a mask in original row order. Separators require visible content on both sides.

```rust
use leno::behavior::filter::{Item, Matching, Row, show};

let rows = [
    Row::Label(0),
    Row::Item(Item::new(12, "Links").group(0)),
    Row::Separator,
    Row::Label(1),
    Row::Item(Item::new(24, "Settings").group(1)),
];

let shown = show(Matching::Fuzzy, "settings", &rows);
assert_eq!(shown.rows(), &[false, false, false, true, true]);
assert!(show(Matching::Fuzzy, "zzz", &rows).empty());
```

Keep matching disabled rows visible but skip them for focus and activation. `Shown::empty` tests for matches regardless of reachability.

## Move the highlight after an edit

Pass the previous key to `edit`. For a new query, automatic highlighting prefers an exact enabled label, then the first reachable match. For unchanged queries, `rows_changed` preserves a reachable key.

```rust
use leno::behavior::filter::{AutoHighlight, Filter, Item, Matching, Row};

let rows = [
    Row::Item(Item::new(1, "Settings panel")),
    Row::Item(Item::new(2, "Settings")),
    Row::Item(Item::new(3, "Work")),
];
let mut filter = Filter::new(Matching::Fuzzy, AutoHighlight::On);
assert_eq!(filter.open(&rows), None);
let key = filter.edit("settings", None, &rows);
assert_eq!(key, Some(2));
assert_eq!(filter.rows(&rows).len(), 2);
assert_eq!(filter.rows_changed(key, &rows[..1]), Some(1));
assert_eq!(filter.clear(key, &rows), None);
```

`AutoHighlight::Off` leaves a changed query without a highlight. `On` chooses one for a nonblank query. `Always` also chooses one on an empty query. Store the returned key even when it is `None`, otherwise Enter may act on stale data.

## Choose a matching policy

`Item::search` adds words to find an item by. They count a little less than its label. Fuzzy search ignores case and accents and ranks matches in this order: the whole label, its start, the starts of its words, their initials (`nf` finds "New file"), any part, words spread over label and search text, one typing mistake in a word of four letters or more, then a single letter anywhere.

`listbox::Filter` offers plain substring or prefix matching. Use `Matching::External` for rows already filtered and ordered by a server.

| API | Use |
| --- | --- |
| `Filter::shown`, `rank` | The rows to draw, best match first, with groups kept together |
| `Filter::rows` | The options of `shown` for navigation, without headings and separators |
| `show`, `Shown::visible` | Hide rows without changing their order |
| `open`, `edit`, `clear` | Update the query and return a proposed highlight key |
| `rows_changed` | Reconcile a highlight after data arrives |
| `close` | Take the last query and clear the typing state |
