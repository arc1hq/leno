# Compose behaviors

Combine popup state, roving focus and selection in a keyboard-accessible filter panel.

## Decide who owns each value

Focus and selection can target different rows. Keep the selection when the panel closes.

| Question | Owner |
| --- | --- |
| Is the filter panel open? | `Popup` |
| Which row is the Tab stop? | `RovingFocus` |
| Which filters are checked? | `Selection` |
| Which element has keyboard focus? | The host window |

## Connect the three behaviors

The test uses strings for item keys and numbers for element handles. In an app, retain the models between events and bind rows as they mount.

```rust
use leno::{Popup, Reason};
use leno::behavior::{
    roving::{Arrow, Effect, Item, Key, KeyEvent, RovingFocus},
    selection::Selection,
};

let mut panel = Popup::closed();
let mut rows = RovingFocus::default();
let mut filters = Selection::default();
panel.open("filters", Reason::TriggerPress);

rows.bind(Item::new("notes", 10));
rows.bind(Item::new("links", 20));
rows.after_bind(None);
rows.focused(&10);

let down = KeyEvent::new(Key::Arrow(Arrow::Down));
let next = rows.keydown(down, &10).unwrap();
assert_eq!(next.effect, Some(Effect::Focus(20)));
assert!(filters.is_empty());

rows.focused(&20);
filters.toggle(&next.key);
panel.close(Reason::EscapeKey);

assert!(!panel.is_open());
assert_eq!(filters.picked(), &["links"]);
```

## Route input once

1. On open, mount the rows and request focus on the current stop. Report the actual focus event with `focused`.
2. Pass navigation keys to `keydown`. Leave unhandled keys to the host. When a move asks for focus, use the element handle in the effect.
3. On Space or pointer activation, pass the activated row’s **key** to `toggle`. Render each checked state from `contains`. Share one activation handler to avoid toggling twice on a synthesized click.
4. On Escape, dismiss the innermost popup and return focus to the trigger if it still exists. Unbind rows as they leave. Keep the selection in the parent.

## Change the commit policy

For a panel with Apply and Cancel, edit a clone. Dismissing the panel can discard the draft without reversing each operation.

```rust
use leno::behavior::selection::Selection;

let mut saved = Selection::of(vec!["links"]);
let mut draft = saved.clone();
draft.toggle(&"notes");
assert!(!saved.contains(&"notes"));

saved = draft;
assert!(saved.holds_all(&["links", "notes"]));
```

## Test the boundary

Repeat the sequence with a pointer. Remove the focused row, reorder the rest and reopen the panel. Check selected keys and requested focus in unit tests. Verify actual focus in an adapter test.

`Popup` records visibility, trigger identity and the change reason. Use `PopupController` for outside presses, nested layers, timed hover or exit animations. In Rune, `leno_rune::popover::new` binds a single trigger. A shared panel with multiple triggers needs the controller directly.
