# Selection

Select stable keys individually, in bulk or by extending a range from an anchor.

## Track checked rows

`Selection<T>` toggles independent keys and keeps the first occurrence of each. Render rows with `contains`. After deletion, pass the remaining keys to `keep`.

```rust
use leno::behavior::selection::Selection;

let mut filters = Selection::of(vec!["Links", "Work", "Links"]);
filters.toggle(&"Settings");
assert!(filters.contains(&"Settings"));
filters.keep(&["Links", "Settings"]);
assert_eq!(filters.picked(), ["Links", "Settings"]);
```

`Selection::toggle_all` replaces the entire selection with the supplied keys, or clears everything if all those keys are selected. To keep hidden rows selected during a bulk action, use `Choice` with `Input::Flip`.

## Choose or toggle

Use `Choice<K>` for anchored selection. `Choose` replaces on click. `Press` toggles on Space or Control/Command-click. Both set the next range anchor.

```rust
use leno::behavior::choice::{Choice, Input};

let mut items = Choice::multiple(vec![]);
items.on(Input::Choose("Links"));
items.on(Input::Press("Settings"));
assert_eq!(items.value(), ["Links", "Settings"]);

items.on(Input::Press("Links"));
assert_eq!(items.value(), ["Settings"]);
assert_eq!(items.anchor(), Some(&"Links"));
```

`Choice::single(None)` allows an empty choice. `.required()` protects the last key from user removal but permits an empty initial state. Supply an initial key when required at startup.

## Extend a range

The anchor holds a key and selection snapshot. Shift gestures rebuild from that snapshot, so shortening a range releases extra rows. Both endpoints count in either direction.

```rust
use leno::behavior::choice::{Choice, Input};

let order = ["Work", "Links", "Settings", "Notes", "Files"];
let mut picks = Choice::multiple(vec!["Work"]);
picks.on(Input::Press("Settings"));

picks.on(Input::Range("Files", &order));
assert_eq!(picks.value(), ["Work", "Settings", "Notes", "Files"]);
picks.on(Input::Range("Notes", &order));
assert_eq!(picks.value(), ["Work", "Settings", "Notes"]);

picks.on(Input::Extend {
    to: "Links",
    order: &order,
    from: None,
    additive: false,
});
assert_eq!(picks.value(), ["Links", "Settings"]);
```

`Range` preserves the snapshot and appends new keys in list order. Use `Extend` with `additive: false` to replace the selection with just the interval. In multiple mode, a missing target leaves the selection alone. If the anchor is missing, Leno tries `from` and then the target. In single mode both inputs choose the target.

## Protect locked rows

The first `on_if` check limits eligible keys. The second inspects the full proposal, so it can protect a key even during replacement.

```rust
use leno::behavior::choice::{Checked, Choice, Input};

let rows = ["Owner", "Editor", "Guest"];
let mut people = Choice::multiple(vec!["Owner"]).limited_to(3);
let unlocked = |key: &&str| *key != "Owner";
let keeps_owner = |next: &[&str]| next.contains(&"Owner");

people.on_if(Input::Flip(&rows), unlocked, keeps_owner);
assert_eq!(people.checked(&rows), Checked::On);
people.on_if(Input::Flip(&rows), unlocked, keeps_owner);
assert_eq!(people.value(), ["Owner"]);

people.set_anchor(Some("Guest"));
assert!(!people.on_if(Input::Choose("Editor"), unlocked, keeps_owner));
assert_eq!(people.value(), ["Owner"]);
assert_eq!(people.anchor(), Some(&"Guest"));
```

Rejection preserves the value and anchor. `limited_to(n)` rejects oversized gestures without truncating ranges. Acceptance runs at most once, only for changed ordered keys within limits.

## Connect keyboard focus

Move focus with `RovingFocus`. For Shift plus an arrow, pass the previous key as fallback anchor. Plain arrows leave selection unchanged. Use `set_anchor` to begin the next range at the focused row.

```rust
use leno::behavior::choice::{Choice, Input};
use leno::behavior::roving::{Arrow, Effect, Item, Key, KeyEvent, RovingFocus};

let order = ["Links", "Settings", "Work"];
let mut focus = RovingFocus::default();
for (index, key) in order.iter().copied().enumerate() {
    focus.bind(Item::new(key, index));
}
focus.after_bind(None);
focus.focused(&0);
let mut picks = Choice::multiple(vec![]);
let mut down = KeyEvent::new(Key::Arrow(Arrow::Down));
down.modifiers.shift = true;
let moved = focus.keydown(down, &0).unwrap();

if moved.shift {
    picks.on(Input::Extend {
        to: moved.key,
        order: &order,
        from: Some(moved.from),
        additive: true,
    });
}
assert_eq!(moved.effect, Some(Effect::Focus(1)));
assert_eq!(picks.value(), ["Links", "Settings"]);
```

The host applies the focus effect, renders the focus ring separately from selection, and exposes each row's selected state to assistive technologies. For a virtual list, supply the full logical key order, including unmounted rows. Pass the same eligibility check for pointer, keyboard and bulk actions.

## Reconcile application state

Retain `Choice` across renders. Use unique keys that survive sorting. Indices work only for fixed positions.

- Use `Set` when an owner supplies a new value. Duplicate keys collapse to the first occurrence. Reordering the same members preserves the anchor. Changing membership resets it.
- Use `Keep` after deletion. It also prunes the anchor snapshot. Avoid sending it for a temporary filter if hidden rows should stay selected.
- Both inputs reconcile external data even if it falls outside `required` or `limited_to`. Apply application constraints before accepting that data.

## API reference

Import `Choice`, `Checked` and `Input` from `leno::behavior::choice`.

| API | Behavior |
| --- | --- |
| `value()`, `first()`, `is_chosen(key)` | Read the ordered keys, the first key or membership. |
| `checked(keys)` | Return `Off`, `Mixed` or `On` for a group. An empty group is off. |
| `on(input)` | Apply an input. Returns whether the ordered keys changed. The anchor can still move when this returns false. |
| `on_if(input, selectable, accept)` | Filter eligible keys and approve or reject the proposal. |
| `after(input)` | Preview the next keys without changing state. It uses the same rules as `on`. |
| `anchor()`, `set_anchor(key)` | Read the range origin or save a new one. Pass `None` to forget it. |
| `All(keys)`, `None(keys)`, `Flip(keys)` | Add, remove or toggle the group as a unit. Keys outside the group stay untouched. Single mode ignores `All` and `Flip`. |
| `Clear` | Request an empty selection and forget the range. |

## Test the range policy

Use `Selection<T>` for trimming a span from inside. At the same endpoint, `Choice` includes the row and `Selection::range` trims it away.

```rust
use leno::behavior::choice::{Choice, Input};
use leno::behavior::selection::Selection;

let rows = [1, 2, 3, 4];
let mut picks = Choice::multiple(vec![]);
picks.on(Input::Press(1));
picks.on(Input::Range(4, &rows));
picks.on(Input::Range(3, &rows));
assert_eq!(picks.value(), [1, 2, 3]);

let mut span = Selection::default();
span.toggle(&1);
span.range(&rows, &4);
span.range(&rows, &3);
assert_eq!(span.picked(), [1, 2]);
```

Also test an anchor that leaves the list, a rejected range that would exceed the limit, and a select-all action over filtered rows. Check both the selected keys and the next Shift gesture.
