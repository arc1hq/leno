# RovingFocus

Give a toolbar, tab strip or list one Tab stop and move focus between items with arrow keys.

## Wire a toolbar

Store one `RovingFocus` per group. Each stable key, such as `"italic"`, can outlive its current element handle. This headless example uses integer handles.

```rust
use leno::behavior::roving::{
    Arrow, Effect, Item, Key, KeyEvent, Options, Orientation, RovingFocus,
};

let mut group = RovingFocus::new(Options {
    axis: Orientation::Horizontal.into(),
    ..Options::default()
});
let bold = Item::new("bold", 10);
let italic = Item::new("italic", 20);
group.bind(bold.clone());
group.bind(italic.clone());
group.after_bind(None);

assert_eq!(group.tab_index(&bold), 0);
assert_eq!(group.tab_index(&italic), -1);

group.focused(&10);
let right = KeyEvent::new(Key::Arrow(Arrow::Right));
let movement = group.keydown(right, &10).unwrap();
assert_eq!(movement.key, "italic");
assert_eq!(movement.effect, Some(Effect::Focus(20)));

group.blurred(&10);
group.focused(&20);
assert_eq!(group.stop(), Some(&"italic"));
```

Tab reaches the item with `tab_index` set to `0`. Items at `-1` still accept direct focus. Apply `Effect::Focus` through the framework. Report actual `focused` and `blurred` events, including pointer focus.

## Choose the entry point

The default group is vertical, stops at either end and remembers the last focused item. Set `Options::looping` to wrap or `Axis::Both` to accept all four arrows in one sequence.

The group ignores items with `focusable = false`. Among the remaining items it chooses the first matching rule.

1. Keep the remembered item, or the current focus holder when `remember` is false.
2. Choose the first enabled item with `preferred = true`.
3. Choose the first enabled item.
4. If all are disabled, choose the first focusable item.

For manual tabs, set `remember = false` and mark the selected tab as preferred. Arrow navigation can then leave selection unchanged. Tab reenters on the selected tab.

Expose disabled state to assistive technology and block activation. Keep disabled actions focusable for discovery unless the framework requires `focusable = false`.

## Handle keys

Pass the handle of the focused item to `keydown`. Consume the key only when the result is `Some`. At a boundary without looping, the move is handled, `key` equals `from`, and the effect is `None`.

| Key | Default behavior |
| --- | --- |
| Up and Down | Previous and next in a vertical group |
| Left and Right | Previous and next in a horizontal group, reversed with `event.rtl` |
| Home and End | First and last focusable items on either axis |
| Shift with a movement key | Preserve `Move::shift` so the application can extend a selection |
| Alt, Control, Command, or an already handled key | Leave the key to the host |
| Tab, Enter, Space, Page Up and Page Down | Let the host handle traversal, activation or paging |

Map Control or Command to `event.modifiers.command`. Check `Field::keeps_key` before forwarding editor events so the caret can reach the field edge.

## Navigate by position

`keydown_with` replaces the default mapping for uneven layouts. Its callback receives focusable items in group order. Alt and previously handled events bypass it. Reserve other shortcuts explicitly.

```rust
use leno::behavior::roving::{Arrow, Item, Key, KeyEvent, RovingFocus};
use leno::behavior::spatial::nearest_in_direction;

let mut board = RovingFocus::default();
board.bind(Item::new("top", 1).with_props([0., 0., 32., 32.]));
board.bind(Item::new("below", 2).with_props([0., 48., 32., 32.]));
board.bind(Item::new("right", 3).with_props([64., 0., 32., 32.]));
board.after_bind(None);
board.focused(&1);

let right = KeyEvent::new(Key::Arrow(Arrow::Right));
let movement = board.keydown_with(right, &1, |event, from, items| {
    if event.modifiers.command {
        return None;
    }
    match event.key {
        Key::Home => Some(items.first()?.key),
        Key::End => Some(items.last()?.key),
        Key::Arrow(direction) => {
            let boxes: Vec<_> = items.iter().map(|item| item.props).collect();
            let index = nearest_in_direction(from.props, &boxes, direction)?;
            Some(items[index].key)
        }
        _ => None,
    }
});
assert_eq!(movement.unwrap().key, "right");
```

Measure current rectangles as `[x, y, width, height]` in one coordinate space. Directions stay physical in right-to-left layouts. With no candidate, return `None` to pass the arrow through or the current key to consume it.

## Focus a row that renders later

On `Effect::Reveal`, scroll the virtual row into view. Pass the actual active handle to each update, including handles outside the group.

```rust
use leno::behavior::roving::{Effect, Item, RovingFocus};

let mut rows = RovingFocus::default();
rows.bind(Item::new("first", 1));
rows.after_bind(None);
rows.focused(&1);

assert_eq!(rows.focus(Some("last"), Some(&1)), Some(Effect::Reveal("last")));
assert!(rows.needs_task());
assert_eq!(rows.next_task(Some(&1)), None);
assert_eq!(rows.stop(), Some(&"first"));
assert_eq!(rows.pending(), Some(&"last"));

rows.bind(Item::new("last", 9));
let update = rows.after_bind(Some(&1));
assert_eq!(update.effect, Some(Effect::Focus(9)));
rows.focused(&9);
assert_eq!(rows.pending(), None);
```

When `needs_task()` is true, schedule `next_task` for the next event-loop turn and apply its effect. If the row is still missing, the group restores a visible Tab stop and waits without polling.

Call `cancel` on an outside press or a key handled elsewhere. If the original row loses focus during a render, call `blur_settled` after the update with its current connection state and active handle. A late row should never take focus from another control.

## Recover after removal

Call `unbind` when an element leaves. If the focused item returns with the same key during the update, `after_bind` can request focus on its replacement.

For permanent deletion, use `focus_recovery::FocusRecovery`. Supply paths from the focused element to the root. The innermost bound item owns focus. Flush after removal.

```rust
use leno::behavior::focus_recovery::FocusRecovery;

let mut recovery = FocusRecovery::new();
recovery.bind(1, "folder", None, &[]);
recovery.bind(2, "file", Some(1), &[]);
recovery.focus_in(&[3, 2, 1]);
recovery.unbind(&2, &[]);

let request = recovery.flush(&[], |id| *id == 1, |lost| lost.props);
let focus = request.unwrap();
assert_eq!(focus.element, 1);
assert!(focus.prevent_scroll);
```

Here the file stores its parent handle in `props`. If a dialog took focus during deletion, pass its active path to `flush` and recovery will leave it alone. For an item that simply moved, `focus_recovery::KeepFocus` can retry the current target after rendering and again on the next turn.

## Test the handoff

Run `cargo test -p leno --doc roving`. Test that a disabled action reached by arrow navigation cannot activate. Request an unmounted row, move focus outside and bind the row. Verify focus stays outside.

## API reference

Import the group and its event types from `leno::behavior::roving`.

If the framework already owns the Tab stop, use `roving::step` to compute just the next reachable index in a `Collection`. Rune's tab strip takes this approach. Its lower-level configuration, `Rove`, wraps by default. Set `looping` explicitly when switching between these APIs.

| Method | When to use it |
| --- | --- |
| `bind`, `bind_at`, `unbind` | Track elements as they mount and leave. Use unique keys within the group. |
| `reorder`, `item_mut` | Update navigation order or item properties after a layout or state change. |
| `after_bind` | Finish a batch, apply the optional effect and inspect `items_changed` for joins or removals. |
| `check` | Recompute the stop after a preference or eligibility change. |
| `tab_index`, `claim` | Render the Tab stop. Before binding, the first eligible item can claim it. |
| `stop`, `stop_of`, `items` | Read the stop key, find the group's stop element from a member, or iterate focusable items. |
| `stop_for` | Predict the stop for a different preference without changing it. |
| `keydown`, `keydown_with` | Handle a key with the default or a custom navigation policy. |
| `focused`, `blurred` | Report actual focus changes, including pointer-driven ones. |
| `remember`, `reset` | Set the next entry point without moving focus, or forget it and call `check` again. |
| `focus`, `focus_failed` | Request a key or the group's stop, and report a failed focus attempt for retry. |
| `pending`, `needs_task`, `next_task` | Inspect a waiting move and drive its next scheduled retry. |
| `blur_settled`, `cancel` | Recheck a blur after rendering or explicitly abandon pending work. |
| `destroy` | Drop bindings and pending requests while retaining the options. |
