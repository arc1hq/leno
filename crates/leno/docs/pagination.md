# Pagination

Choose which page numbers to show, and where the gaps go.

## Keep the row the same width

`items` has the same length on every page, so the next button stays under the pointer. Draw every item at the same width. `digits` says how wide the largest number is.

```rust
use leno::pattern::pagination::{Count, Item, Pages};

let pages = Pages::new(10, Count::Known(20));
assert_eq!(
    pages.items(),
    [
        Item::Page(1),
        Item::GapBefore,
        Item::Page(9),
        Item::Page(10),
        Item::Page(11),
        Item::GapAfter,
        Item::Page(20),
    ]
);
assert_eq!(pages.items().len(), Pages::new(1, Count::Known(20)).items().len());
```

A gap never stands for one page, because the page itself fits there. Use `siblings` and `boundaries` to show more pages around the current one and at the ends.

## Page without a count

Some sources only say whether there is another page. The row then ends with the next page and a gap. `Item::Room` is an empty place that later pages fill.

```rust
use leno::pattern::pagination::{Count, Item, Pages};

let pages = Pages::new(2, Count::Unknown { more: true });
assert_eq!(pages.next(), Some(3));
assert_eq!(pages.items()[2..4], [Item::Page(3), Item::GapAfter]);
assert_eq!(pages.items()[4], Item::Room);
```

## Change the page

`previous` and `next` are `None` at the ends. `press` is `None` for the current page and for pages that do not exist. `page_count` turns a number of items into a number of pages.

```rust
use leno::pattern::pagination::{Count, Pages, page_count};

let pages = Pages::new(1, Count::Known(page_count(95, 10)));
assert_eq!((pages.previous(), pages.next()), (None, Some(2)));
assert_eq!(pages.press(10), Some(10));
assert_eq!(pages.press(11), None);
```
