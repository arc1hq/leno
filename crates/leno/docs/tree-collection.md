# TreeCollection

Derive visible rows and checkbox states from a keyed hierarchy that retains collapsed descendants.

## Describe the hierarchy

Assign each node a stable key and optional parent. Children can precede parents. Siblings follow input order. Nodes with children become branches automatically. Mark empty folders with `branch()` for deferred loading.

```rust
use leno::behavior::tree_collection::{Node, Position, TreeCollection};

let tree = TreeCollection::new([
    Node::new("workspace", None),
    Node::new("active", Some("workspace")),
    Node::new("links", Some("active")),
    Node::new("archive", Some("workspace")).branch(),
]);
assert_eq!(tree.ancestors(&"links"), ["workspace", "active"]);
assert_eq!(tree.level(&"links"), 3);
assert_eq!(tree.position(&"archive"), Position { index: 2, size: 2 });
assert!(tree.is_branch(&"archive"));
assert_eq!(&*tree.visible(&["active"]), ["workspace"]);
let open = tree.visible(&["workspace", "active"]);
assert_eq!(&*open, ["workspace", "active", "links", "archive"]);
```

Accessibility levels and sibling positions start at one. `TreeRow` indices start at zero. Check external keys with `has`. The index keeps the first duplicate, treats missing parents as roots and breaks cycles. Validate input separately to report errors.

## Start from file paths

`tree_from_paths` groups slash-separated paths, deduplicates entries and puts folders first at each level. A trailing slash marks an empty folder. Use `tree_data_nodes` to index every node and `visible_tree_rows` for a flat view that borrows the original labels.

```rust
use leno::behavior::tree_collection::{
    TreeCollection, tree_data_nodes, tree_from_paths, visible_tree_rows,
};

let items = tree_from_paths(&["notes.txt", "samples/a", "samples/b", "empty/"]);
let tree = TreeCollection::new(tree_data_nodes(&items));
assert_eq!(tree.children(None), ["samples", "empty", "notes.txt"]);

let rows = visible_tree_rows(&items, &["samples".to_owned()]);
assert_eq!(rows[1].item.value, "samples/a");
assert_eq!(rows[1].level, 2);
assert_eq!(rows[1].index, 1);
```

## Check a whole branch

Compute `checked_states` once per checked value, then read each row’s state, including mixed parents. `toggle_checked` proposes a value for the app to accept.

```rust
use leno::behavior::tree_collection::{CheckStrategy, Checked, Node, TreeCollection};

let tree = TreeCollection::new([
    Node::new("all", None),
    Node::new("links", Some("all")),
    Node::new("settings", Some("all")),
]);
let states = tree.checked_states(&["links"], CheckStrategy::Leaf);
assert_eq!(states.get(&"all"), Checked::Mixed);

let active = tree.toggle_checked(&["links"], &"all", CheckStrategy::Trunk, |_| true);
assert_eq!(active, ["all"]);
let locked = tree.toggle_checked(&[], &"all", CheckStrategy::Leaf, |k| *k != "settings");
assert_eq!(locked, ["links"]);
```

With cascading checks, a branch key represents its subtree. Unloaded branches count as leaves. Rebuild the collection with the same checked key to include newly loaded children.

| Strategy | Keys returned after a toggle |
| --- | --- |
| `Leaf` | Checked nodes without known children |
| `Trunk` | Outermost fully checked nodes, compressing entire checked subtrees |
| `Branch` | Every fully checked branch and leaf |
| `Independent` | Individual toggled keys, with no cascading or mixed parents |

## Keep focus and checks independent

Use `visible` to construct a keyboard collection and resolve the focused key again after expansion changes. Before collapsing a branch containing the active row, move focus to a visible ancestor. Keep expansion, focus and checks as separate application values.

Rejecting a branch protects descendants during a cascading toggle. To block direct presses too, have the predicate reject each descendant.
