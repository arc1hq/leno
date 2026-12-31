use super::{Checked, Group};

const ALL: [&str; 3] = ["summary", "details", "notes"];

fn sorted(group: &Group<&'static str>) -> Vec<&'static str> {
    let mut checked = group.checked().to_vec();
    checked.sort_unstable();
    checked
}

#[test]
fn the_parent_cycles_from_the_partial_choice_to_all_to_none_and_back() {
    let mut group = Group::new(vec!["notes"]);
    assert_eq!(group.parent(&ALL), Checked::Mixed);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::On);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::Off);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.checked(), ["notes"]);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::On);
}

#[test]
fn a_child_press_starts_the_cycle_again_from_the_new_choice() {
    let mut group = Group::new(vec!["notes"]);
    group.press_parent(&ALL, &[]);
    group.press(&"details");
    assert_eq!(sorted(&group), ["notes", "summary"]);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::On);
    group.press_parent(&ALL, &[]);
    group.press_parent(&ALL, &[]);
    assert_eq!(sorted(&group), ["notes", "summary"]);
}

#[test]
fn with_no_partial_choice_the_parent_only_flips_between_all_and_none() {
    let mut group = Group::new(Vec::new());
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::On);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::Off);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.parent(&ALL), Checked::On);
}

#[test]
fn disabled_children_keep_their_state_through_the_cycle() {
    let disabled = ["summary", "details"];
    let mut group = Group::new(vec!["summary"]);
    group.press_parent(&ALL, &disabled);
    assert_eq!(sorted(&group), ["notes", "summary"]);
    group.press_parent(&ALL, &disabled);
    assert_eq!(group.checked(), ["summary"]);
    group.press_parent(&ALL, &disabled);
    assert_eq!(sorted(&group), ["notes", "summary"]);
}

#[test]
fn the_parent_drops_a_value_all_does_not_list_and_follows_the_order_of_all() {
    let mut group = Group::new(vec!["notes", "stray"]);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.checked(), ALL);
    group.press_parent(&ALL, &[]);
    assert_eq!(group.checked(), [""; 0]);
}

#[test]
fn repeated_child_keys_do_not_stick_the_parent_on_checked() {
    let mut group = Group::new(vec!["notes", "summary"]);
    let rows = ["summary", "summary", "notes"];
    group.press_parent(&rows, &[]);
    assert_eq!(group.checked(), [""; 0]);
    group.press_parent(&rows, &[]);
    assert_eq!(group.checked(), ["summary", "notes"]);
}
