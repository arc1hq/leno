use super::{Count, Item, Pages, page_count};

fn known(page: usize, count: usize) -> Pages {
    Pages::new(page, Count::Known(count))
}

fn open(page: usize, more: bool) -> Pages {
    Pages::new(page, Count::Unknown { more })
}

fn line(pages: Pages) -> String {
    let words: Vec<_> = pages
        .items()
        .into_iter()
        .map(|item| match item {
            Item::Page(page) => page.to_string(),
            Item::GapBefore => "<".into(),
            Item::GapAfter => ">".into(),
            Item::Room => "_".into(),
        })
        .collect();
    words.join(" ")
}

#[test]
fn counts_that_fit_show_every_page() {
    assert_eq!(line(known(1, 0)), "");
    assert_eq!(line(known(1, 1)), "1");
    assert_eq!(line(known(4, 7)), "1 2 3 4 5 6 7");
}

#[test]
fn long_counts_keep_the_ends_and_the_neighbors() {
    let every: Vec<_> = (1..=8).map(|page| line(known(page, 8))).collect();
    assert_eq!(every[..4], ["1 2 3 4 5 > 8"; 4]);
    assert_eq!(every[4..], ["1 < 4 5 6 7 8"; 4]);
    assert_eq!(line(known(5, 10)), "1 < 4 5 6 > 10");
    assert_eq!(line(known(1, 10)), "1 2 3 4 5 > 10");
    assert_eq!(line(known(4, 10)), "1 2 3 4 5 > 10", "no gap for one page");
    assert_eq!(line(known(7, 10)), "1 < 6 7 8 9 10");
    assert_eq!(
        line(known(500_000, 1_000_000)),
        "1 < 499999 500000 500001 > 1000000"
    );
}

#[test]
fn siblings_and_boundaries_widen_the_row() {
    assert_eq!(line(known(10, 20).siblings(0)), "1 < 10 > 20");
    assert_eq!(line(known(10, 20).siblings(2)), "1 < 8 9 10 11 12 > 20");
    assert_eq!(line(known(10, 20).boundaries(2)), "1 2 < 9 10 11 > 19 20");
    assert_eq!(line(known(10, 20).boundaries(0)), "< 9 10 11 >");
    assert_eq!(line(known(1, 20).boundaries(0)), "1 2 3 4 >");
    assert_eq!(line(known(20, 20).boundaries(0)), "< 17 18 19 20");
    let wide = open(3, true).siblings(usize::MAX).boundaries(usize::MAX);
    assert_eq!(wide.items().len(), 203);
}

#[test]
fn the_row_keeps_its_length_and_order_on_every_page() {
    for (siblings, boundaries) in [(1, 1), (2, 1), (0, 0), (3, 2), (1, 2), (0, 1), (1, 0)] {
        let slots = 2 * siblings + 2 * boundaries + 3;
        for count in [1, 2, 7, 8, 9, 10, 23, 100] {
            for page in 1..=count {
                let pages = known(page, count);
                check(
                    pages.siblings(siblings).boundaries(boundaries),
                    slots.min(count),
                );
            }
        }
        for page in 1..60 {
            for more in [true, false] {
                let pages = open(page, more);
                check(pages.siblings(siblings).boundaries(boundaries), slots);
            }
        }
    }
}

fn check(pages: Pages, length: usize) {
    let items = pages.items();
    let place = format!("{pages:?}: {}", line(pages));
    assert_eq!(items.len(), length, "{place}");
    let mut last = 0;
    let mut skipped = false;
    let mut numbers = Vec::new();
    for item in items {
        match item {
            Item::Page(page) => {
                if skipped {
                    assert!(page > last + 2, "a gap hides two pages or more, {place}");
                } else {
                    assert_eq!(page, last + 1, "{place}");
                }
                numbers.push(page);
                (last, skipped) = (page, false);
            }
            Item::GapBefore | Item::GapAfter => skipped = true,
            Item::Room => {}
        }
    }
    assert!(numbers.contains(&pages.page()), "{place}");
}

#[test]
fn an_unknown_count_shows_pages_as_they_are_found() {
    assert_eq!(line(open(1, true)), "1 2 > _ _ _ _");
    assert_eq!(line(open(4, true)), "1 2 3 4 5 > _");
    assert_eq!(line(open(5, true)), "1 2 3 4 5 6 >");
    assert_eq!(line(open(6, true)), "1 < 4 5 6 7 >");
    assert_eq!(line(open(3, false)), "1 2 3 _ _ _ _");
    assert_eq!(line(open(9, false)), "1 < 5 6 7 8 9");
    assert_eq!(open(4, true).count(), None);
}

#[test]
fn steps_stop_at_the_ends_and_pages_stay_in_range() {
    let ends = |pages: Pages| (pages.previous(), pages.next());
    assert_eq!(ends(known(1, 3)), (None, Some(2)));
    assert_eq!(ends(known(3, 3)), (Some(2), None));
    assert_eq!(ends(known(1, 0)), (None, None));
    assert_eq!(ends(open(2, true)), (Some(1), Some(3)));
    assert_eq!(ends(open(2, false)), (Some(1), None));
    assert_eq!(known(9, 4).page(), 4);
    assert_eq!(known(0, 4).page(), 1);
    assert_eq!(known(2, 4).press(2), None);
    assert_eq!(known(2, 4).press(4), Some(4));
    assert_eq!(known(2, 4).press(5), None);
    assert_eq!(known(2, 4).press(0), None);
}

#[test]
fn digits_follow_the_largest_number() {
    assert_eq!(known(1, 9).digits(), 1);
    assert_eq!(known(1, 10).digits(), 2);
    assert_eq!(known(5, 1000).digits(), 4);
    assert_eq!(open(9, true).digits(), 2);
}

#[test]
fn items_fill_pages_rounded_up() {
    let counts = [(95, 10), (100, 10), (101, 10), (0, 10), (10, 0)];
    let pages = counts.map(|(items, per_page)| page_count(items, per_page));
    assert_eq!(pages, [10, 10, 11, 1, 10]);
}
