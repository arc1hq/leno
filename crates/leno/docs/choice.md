# Choice

Enforce single or multiple selection, required values and limits over stable keys.

## Checkbox state

Activating a mixed checkbox requests a checked value. The application decides whether to accept it.

```rust
use leno::behavior::choice::Checked;

assert!(Checked::Off.pressed());
assert!(Checked::Mixed.pressed());
assert!(!Checked::On.pressed());
```

## Require a choice

Supply the initial selection. A required group blocks user actions that would remove the last choice. `on` reports whether the ordered keys changed.

```rust
use leno::behavior::choice::{Choice, Input};

let mut size = Choice::single(Some("Small")).required();
assert!(!size.on(Input::Press("Small")));
assert!(size.on(Input::Choose("Large")));
assert_eq!(size.first(), Some(&"Large"));
```

Use `Choose` to replace, `Press` to toggle and `is_chosen` to render membership. A form reset via `Set` can clear even a required group.

## Keep filters local

Apply a bulk operation to the visible keys. Preserve hidden selections and show a mixed indicator when only some visible rows are selected.

```rust
use leno::behavior::choice::{Checked, Choice, Input};

let mut types = Choice::multiple(vec!["Images", "Documents"]).limited_to(3);
let visible = ["Images", "Videos"];
assert_eq!(types.checked(&visible), Checked::Mixed);
assert_eq!(types.after(Input::All(&visible)), ["Images", "Documents", "Videos"]);
assert_eq!(types.value().len(), 2);

types.on(Input::All(&visible));
assert!(!types.on(Input::Press("Audio")));
types.on(Input::Flip(&visible));
assert_eq!(types.value(), ["Documents"]);
```

## Approve changes

`on_if` first checks individual keys for eligibility. Its final predicate sees the entire proposed selection. To keep a locked item selected during replacement, check that the proposal still contains it. A rejected proposal leaves the old anchor intact.

When using `RovingFocus`, move the focus stop independently. For Shift navigation, feed the new key and current logical order to `Range`. To replace the old keys with just the interval, use `Extend` with `additive: false`.

## API reference

| API | Use |
| --- | --- |
| `single`, `multiple` | Choose the selection policy. |
| `after` | Preview a gesture without committing it. |
| `checked` | Compute the group indicator from a slice of keys. |
| `Keep` | Reconcile with keys still present in the underlying data. |
| `set_anchor` | Choose where the next range starts. |

Filtering is temporary. Reserve `Keep` for actual removals or a deliberate policy of dropping hidden values.
