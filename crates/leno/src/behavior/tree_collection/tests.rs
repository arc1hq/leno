use super::{
    CheckStrategy, Checked, Node, Position, TreeCollection, tree_data_nodes, tree_from_paths,
    visible_tree_rows,
};
use std::rc::Rc;

fn fruit() -> TreeCollection<&'static str> {
    TreeCollection::new([
        Node::new("fruit", None),
        Node::new("apple", Some("fruit")),
        Node::new("berries", Some("fruit")),
        Node::new("straw", Some("berries")),
        Node::new("blue", Some("berries")),
        Node::new("lemon", Some("fruit")),
        Node::new("veg", None),
        Node::new("carrot", Some("veg")),
        Node::new("nuts", None).branch(),
    ])
}

#[test]
fn indexes_siblings_and_roots_with_aria_positions() {
    let tree = fruit();
    assert_eq!(tree.len(), 9);
    assert_eq!(tree.children(None), ["fruit", "veg", "nuts"]);
    assert_eq!(tree.children(Some(&"fruit")), ["apple", "berries", "lemon"]);
    assert_eq!(tree.position(&"berries"), Position { index: 2, size: 3 });
    assert_eq!(tree.level(&"blue"), 3);
    assert_eq!(tree.ancestors(&"blue"), ["fruit", "berries"]);
    assert_eq!(
        tree.descendants(&"fruit"),
        ["apple", "berries", "straw", "blue", "lemon"]
    );
    assert_eq!(tree.level(&"unknown"), 1);
    assert_eq!(tree.position(&"unknown"), Position::default());
    assert_eq!(tree.children(Some(&"unknown")), [] as [&str; 0]);
    assert!(tree.is_branch(&"nuts"));
    assert!(tree.is_branch(&"veg"));
    assert!(!tree.is_branch(&"apple"));
}

#[test]
fn duplicate_orphans_out_of_order_and_cycles_are_bounded() {
    let tree = TreeCollection::new([
        Node::new(2, Some(1)),
        Node::new(1, None),
        Node::new(2, None),
        Node::new(3, Some(9)),
        Node::new(4, Some(5)),
        Node::new(5, Some(4)),
        Node::new(6, Some(6)),
    ]);
    assert_eq!(tree.keys(), [1, 2, 3, 4, 5, 6]);
    assert_eq!(tree.parent(&3), None);
    assert_eq!(tree.ancestors(&5), [4]);
    assert_eq!(tree.level(&6), 1);
}

#[test]
fn caches_snapshots_and_obeys_closed_ancestors() {
    let tree = fruit();
    let mut open = vec!["berries"];
    let first = tree.visible(&open);
    assert_eq!(&*first, ["fruit", "veg", "nuts"]);
    assert!(Rc::ptr_eq(&first, &tree.visible(&["berries"])));
    open.push("fruit");
    assert_eq!(
        &*tree.visible(&open),
        [
            "fruit", "apple", "berries", "straw", "blue", "lemon", "veg", "nuts"
        ]
    );
    assert_eq!(&*first, ["fruit", "veg", "nuts"]);
}

#[test]
fn paths_are_unique_and_folders_first_at_every_level() {
    let items = tree_from_paths(&[
        "readme",
        "src/a",
        "src/lib/é",
        "docs/",
        "src/b",
        "src/a",
        "/src/other",
    ]);
    let tree = TreeCollection::new(tree_data_nodes(&items));
    assert_eq!(
        tree.keys(),
        [
            "src",
            "src/lib",
            "src/lib/é",
            "src/a",
            "src/b",
            "docs",
            "",
            "/src",
            "/src/other",
            "readme"
        ]
    );
    assert!(tree.is_branch(&"docs".to_owned()));
    let shown = visible_tree_rows(&items, &["src".to_owned()]);
    assert_eq!(shown[1].item.label, "lib");
    assert!(std::ptr::eq(shown[0].item, std::ptr::from_ref(&items[0])));
    assert_eq!(shown[1].parent, Some(&items[0].value));
    assert_eq!((shown[2].level, shown[2].index), (2, 2));
    assert_eq!(shown[4].item.children, Some(vec![]));
}

#[test]
fn states_aggregate_only_known_leaves_and_cascade_lazy_branches() {
    let tree = fruit();
    let checked = tree.checked_states(
        &["berries", "apple", "nuts", "unknown"],
        CheckStrategy::Leaf,
    );
    assert_eq!(checked.get(&"fruit"), Checked::Mixed);
    for node in ["berries", "straw", "blue", "apple", "nuts"] {
        assert_eq!(checked.get(&node), Checked::On);
    }
    assert_eq!(checked.get(&"unknown"), Checked::Off);
    assert_eq!(checked.get(&"veg"), Checked::Off);
    let loaded = TreeCollection::new([Node::new("nuts", None), Node::new("pecan", Some("nuts"))]);
    assert_eq!(
        loaded
            .checked_states(&["nuts"], CheckStrategy::Leaf)
            .get(&"pecan"),
        Checked::On
    );
}

#[test]
fn toggle_reports_requested_strategy_in_tree_order() {
    let tree = fruit();
    for (strategy, expected) in [
        (CheckStrategy::Leaf, vec!["straw", "blue"]),
        (CheckStrategy::Branch, vec!["berries", "straw", "blue"]),
        (CheckStrategy::Trunk, vec!["berries"]),
    ] {
        assert_eq!(
            tree.toggle_checked(&[], &"berries", strategy, |_| true),
            expected
        );
    }
    assert_eq!(
        tree.toggle_checked(
            &["berries", "apple"],
            &"lemon",
            CheckStrategy::Trunk,
            |_| true
        ),
        ["fruit"]
    );
    assert_eq!(
        tree.toggle_checked(&["apple", "carrot"], &"fruit", CheckStrategy::Leaf, |_| {
            true
        }),
        ["apple", "straw", "blue", "lemon", "carrot"]
    );
    assert_eq!(
        tree.toggle_checked(&["fruit"], &"fruit", CheckStrategy::Leaf, |_| true),
        Vec::<&str>::new()
    );
}

#[test]
fn refused_branches_shield_descendants_and_mixed_branches_uncheck() {
    let tree = fruit();
    let allowed = |k: &&str| !matches!(*k, "berries" | "lemon");
    assert_eq!(
        tree.toggle_checked(&["lemon"], &"fruit", CheckStrategy::Leaf, allowed),
        ["apple", "lemon"]
    );
    assert_eq!(
        tree.toggle_checked(&["blue"], &"berries", CheckStrategy::Leaf, allowed),
        ["blue"]
    );
    let next = tree.toggle_checked(&["blue"], &"fruit", CheckStrategy::Leaf, allowed);
    assert_eq!(next, ["apple", "blue"]);
    assert_eq!(
        tree.toggle_checked(&next, &"fruit", CheckStrategy::Leaf, allowed),
        ["blue"]
    );
}

#[test]
fn independent_values_never_cascade_or_reorder() {
    let tree = fruit();
    let independent = CheckStrategy::Independent;
    assert_eq!(
        tree.checked_states(&["fruit"], independent).get(&"apple"),
        Checked::Off
    );
    assert_eq!(
        tree.toggle_checked(&["veg"], &"apple", independent, |_| true),
        ["veg", "apple"]
    );
    assert_eq!(
        tree.toggle_checked(&["veg", "apple"], &"veg", independent, |_| true),
        ["apple"]
    );
}
