# FocusRecovery

Restore focus after an item is removed or remounted under a new element handle.

## Remove a recipient

Register each recipient’s handle, stable key and fallback data. Pass the active path from the focused element to the root. The innermost registered item owns focus even when a nested remove button is active.

```rust
use leno::behavior::focus_recovery::FocusRecovery;

let mut recipients = FocusRecovery::new();
recipients.bind(10, "alex", 1, &[]);
recipients.bind(20, "sam", 10, &[]);
recipients.focus_in(&[21, 20, 1]);
assert_eq!(recipients.holder(), Some(&20));

recipients.unbind(&20, &[]);
assert!(recipients.needs_flush());
let request = recipients.flush(
    &[],
    |id| [1, 10].contains(id),
    |lost| Some(lost.props),
);
let target = request.unwrap();
assert_eq!(target.element, 10);
assert!(target.prevent_scroll);
```

Here `props` holds the previous recipient’s handle or, for the first recipient, the input handle. For bulk removals, resolve the fallback from surviving items. Disconnected targets are ignored.

## Let the render finish

After blur or removal, check `needs_flush()`. Schedule one `flush` after rendering with the current active path and a connection check. Pass an empty path if focus fell back to the page. Recovery leaves other focused controls alone.

```rust
use leno::behavior::focus_recovery::FocusRecovery;

let mut tabs = FocusRecovery::new();
tabs.bind(7, "draft", (), &[7]);
tabs.unbind(&7, &[7]);

let confirm_dialog = 9;
let request = tabs.flush(&[confirm_dialog], |_| true, |_| Some(8));
assert_eq!(request, None);
assert!(!tabs.needs_flush());
```

## Move an existing item

Use `KeepFocus` when a card moves between columns. Resolve its handle after rendering and again on the next task. Report actual focus each time.

```rust
use leno::behavior::focus_recovery::{Active, KeepFocus};

let mut restore = KeepFocus::default();
assert_eq!(restore.restore(None::<u32>, Active::Detached), None);
let focus = restore.restore(Some(42), Active::Page).unwrap();
assert_eq!(focus.element, 42);
assert!(!focus.prevent_scroll);
assert_eq!(restore, KeepFocus::Done);
```

An already focused target or a deliberate move elsewhere needs no intervention. For the latter case, use `Active::Elsewhere`. Create a fresh `KeepFocus` for each keyboard move.

| API | Host responsibility |
| --- | --- |
| `bind`, `unbind` | Track mounts and removals. Rebind to update keys or fallback data. |
| `focus_in`, `focus_out` | Forward focus transitions with target-first paths. |
| `flush` | Resolve a replacement once the surviving elements are known. |
| `keep_focus` | Check a single restoration attempt using the current target and active state. |
| `KeepFocus::restore` | Allow two attempts, then stop. |
