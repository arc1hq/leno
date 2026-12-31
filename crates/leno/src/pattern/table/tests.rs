use super::{Order, Sort};

#[test]
fn another_column_starts_over() {
    let mut sort = Sort::new();
    sort.press("name");
    sort.press("name");
    sort.press("size");
    assert_eq!(sort.order(&"size"), Some(Order::Ascending));
    assert_eq!(sort.order(&"name"), None);
}

#[test]
fn a_column_can_start_from_the_top() {
    let mut sort = Sort::new().descending_first();
    sort.press(1);
    assert_eq!(sort.order(&1), Some(Order::Descending));
    sort.press(1);
    assert_eq!(sort.order(&1), Some(Order::Ascending));
    sort.press(1);
    assert_eq!(sort.column(), None);
}

#[test]
fn an_unsorted_table_keeps_the_given_order() {
    let sort = Sort::<u8>::new();
    let mut rows = [3, 1, 2];
    rows.sort_by(|a, b| sort.apply(a.cmp(b)));
    assert_eq!(rows, [3, 1, 2]);
}
