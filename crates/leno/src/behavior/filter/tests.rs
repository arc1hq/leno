use super::{AutoHighlight, Filter, Item, Matching, Row, show};

fn rows() -> Vec<Row<'static, u8>> {
    vec![
        Row::Item(Item::new(1, "Rename")),
        Row::Item(Item::new(2, "Résumé")),
        Row::Item(Item::new(3, "Archive").enabled(false)),
        Row::Item(Item::new(4, "Remove")),
    ]
}

#[test]
fn groups_hide_with_their_label_and_separators_never_dangle_or_double() {
    let rows: Vec<Row<'static, u8>> = vec![
        Row::Separator,
        Row::Label(0),
        Row::Item(Item::new(1, "Copy").group(0)),
        Row::Separator,
        Row::Label(1),
        Row::Item(Item::new(2, "Move").group(1)),
        Row::Separator,
        Row::Item(Item::new(3, "Coffee").search("copy")),
        Row::Separator,
    ];
    let visible = |query| show(Matching::default(), query, &rows).rows().to_vec();
    assert_eq!(
        visible("co"),
        [false, true, true, true, false, false, false, true, false]
    );
    assert_eq!(
        visible("mo"),
        [false, false, false, false, true, true, false, false, false]
    );
    assert!(show(Matching::default(), "zz", &rows).empty());
    assert!(!show(Matching::External, "zz", &rows).empty());
}

#[test]
fn a_query_change_moves_the_highlight_by_auto_highlight() {
    let rows = rows();
    let cases = [
        (AutoHighlight::Off, "re", Some(1), None),
        (AutoHighlight::On, "re", Some(4), Some(1)),
        (AutoHighlight::On, "", Some(4), None),
        (AutoHighlight::Always, "", Some(4), Some(1)),
        (AutoHighlight::Always, "move", None, Some(4)),
        (AutoHighlight::Always, "arch", None, None),
    ];
    for (auto, query, before, after) in cases {
        let mut filter = Filter::new(Matching::default(), auto);
        filter.edit("x", None, &rows);
        assert_eq!(
            filter.edit(query, before, &rows),
            after,
            "{auto:?} {query:?}"
        );
    }

    let mut filter = Filter::new(Matching::default(), AutoHighlight::On);
    let highlight = filter.edit("re", None, &rows);
    assert_eq!(filter.edit("re ", Some(4), &rows), Some(4));
    let fewer = &rows[1..];
    assert_eq!(filter.rows_changed(highlight, fewer), Some(2));
    assert_eq!(filter.rows_changed(Some(4), fewer), Some(4));
}

#[test]
fn search_text_adds_to_the_label() {
    let rows = [Row::Item(Item::new(1, "Theme").search("dark light"))];
    for query in ["theme", "dark", "theme dark"] {
        assert!(!show(Matching::Fuzzy, query, &rows).empty(), "{query}");
    }
}
