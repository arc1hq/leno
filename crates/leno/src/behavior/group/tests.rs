use super::{Group, TIMEOUT};
use crate::Ms;

#[test]
fn the_next_member_opens_at_once_while_one_is_open_or_just_closed() {
    let mut group = Group::new();
    let first = group.open("bold", Ms(0));
    assert!(!first.instant);
    assert_eq!(first.replaces, None);
    let next = group.open("italic", Ms(1000));
    assert!(next.instant);
    assert_eq!(next.replaces, Some("bold"));
    group.close(&"italic", Ms(2000));
    let (soon, late) = (Ms(2000 + TIMEOUT.0 / 2), Ms(2000 + TIMEOUT.0 * 3 / 2));
    assert!(group.instant(soon));
    assert_eq!(group.delay(soon, Ms(600)), Ms::ZERO);
    assert!(!group.instant(late));
    assert_eq!(group.delay(late, Ms(600)), Ms(600));
}
