# TreeReorder

Move an entire subtree using horizontal motion for depth and vertical motion for row position.

## Describe a branch

Supply depth-first order with roots at depth zero. `subtree_end` returns the exclusive index of the first later row at the same or shallower depth.

```rust
use leno::behavior::tree_reorder::{Row, moved_rows, place_of, subtree_end};

let rows = [
    Row::new("Assets", 0),
    Row::new("Icons", 1),
    Row::new("Save.svg", 2),
    Row::new("Photos", 1),
];
assert_eq!(subtree_end(&rows, 1), 3);
assert_eq!(place_of(&rows, 3), Some((Some(0), 1)));

let promoted = moved_rows(&rows, &"Icons", None, 0);
assert_eq!(promoted[2], Row::new("Icons", 0));
assert_eq!(promoted[3], Row::new("Save.svg", 1));
assert_eq!(moved_rows(&rows, &"Icons", Some(&"Save.svg"), 0), rows);
```

`place_of` returns a parent **index** and a zero-based sibling index. `moved_rows` is a low-level splice. Pass it an already valid depth, or use the session to calculate a legal move.

## Move with the keyboard

Bind one keyed handle per row. Space or Enter picks up a branch and all descendants, including hidden rows.

```rust
use leno::Ms;
use leno::behavior::reorder::Key;
use leno::behavior::tree_reorder::{Row, TreeReorder};

let mut tree = TreeReorder::new(vec![
    Row::new("Assets", 0),
    Row::new("Icons", 1),
    Row::new("Save.svg", 2),
    Row::new("Photos", 1),
]);
tree.keydown(&"Icons", Key::Space, Ms(0));
assert!(tree.moving(&"Save.svg"));
tree.keydown(&"Icons", Key::Down, Ms(20));
let drop = tree.keydown(&"Icons", Key::Enter, Ms(30));
let change = drop.proposal.unwrap();
assert_eq!(change.place.parent, Some("Assets"));
assert_eq!(change.place.index, 1);
assert_eq!(change.place.level, 2);
assert_eq!(change.value[3].key, "Save.svg");
tree.sync(change.value, Ms(40));
```

Pass row and parent labels to `tree_reorder_message`. Announced levels start at one and stored depths at zero. Respect keyboard handling flags to prevent a move from also toggling expansion.

## Keep the visible order accurate

| API | How to use it |
| --- | --- |
| `options.visible` | Supply visible keys when branches collapse. Keep hidden descendants in the underlying rows. |
| `options.max_depth` | Limit nesting for the deepest descendant in a moved branch. |
| `pointer_move` | Supply the initial and current points, RTL flag and visible row bounds. Sideways travel uses `options.indent`. |
| `place` | Aim at a visible insertion slot and depth during a grab. |
| `sync`, `rows` | Reconcile changes from the owner and render the resulting draft. |

Call `pointer_start` at the drag threshold. Pass the cancellation flag to `pointer_end` on release. Check for a proposal before saving because concurrent deletion can remove the draft.

## Move the items of a tree

`reflect` takes the app's items and the rows in view. Disabled items then stay where they are, and only branches hold others: a drag over the middle of a branch drops into it. `target` says where to draw the line or the highlight, and `Moved` has the new items.

```rust
use leno::Ms;
use leno::behavior::reorder::Key;
use leno::behavior::tree_collection::{tree_from_paths, visible_tree_rows};
use leno::behavior::tree_reorder::{Moved, Target, TreeReorder};

let items = tree_from_paths(&["guide/start.md", "notes/ideas.md", "todo.md"]);
let shown = visible_tree_rows(&items, &["guide".to_owned()]);
let mut tree = TreeReorder::new(Vec::new());
tree.reflect(&items, &shown);

let key = "todo.md".to_owned();
tree.keydown(&key, Key::Space, Ms(0));
tree.keydown(&key, Key::Right, Ms(10));
assert_eq!(tree.target(), Some(Target::Into("notes".to_owned())));

let drop = tree.release(Ms(20)).proposal.unwrap();
let moved = Moved::new(&items, &drop);
assert_eq!(moved.parent.as_deref(), Some("notes"));
assert_eq!(moved.index, 1);
assert_eq!(moved.items.len(), 2);
```

An item that lands in a closed branch goes after the children that it has. Pass the closed branch under a drag to `Rest::over`. `Rest::take` returns it once the pointer has rested there for `REST`, so that you can open it.
