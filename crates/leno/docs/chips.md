# Chips

Navigate and remove selected chips independently of the filtered suggestion list.

## Keep editing keys in the field

Allow normal editing on `Effect::Pass`. Hand off Left only at the start of the field with no selection. Wait for input composition to finish before handling navigation or deletion.

```rust
use leno::behavior::chips::{Effect, Focus, Input, on};

let values = ["Work", "Settings"];
let count = values.len();
assert_eq!(on(Input::Backspace { empty: false }, count), [Effect::Pass]);
assert_eq!(on(Input::Backspace { empty: true }, count), [Effect::Remove(1)]);
let start = Input::Left { at_start: true };
assert_eq!(on(start, count), [Effect::Focus(Focus::Chip(1))]);
```

## Restore focus after removal

Apply effects in order. The removal index refers to the old list and the focus index refers to the new one. A keyboard deletion targets the next chip if possible, then the preceding chip, then the input.

```rust
use leno::behavior::chips::{Effect, Focus, Input, Key, on};

let mut values = vec!["Work", "Settings", "Links"];
let actions = on(Input::Chip(1, Key::Delete), values.len());
assert_eq!(actions, [Effect::Remove(1), Effect::Focus(Focus::Chip(1))]);
values.remove(1);
assert_eq!(values[1], "Links");

let remove = on(Input::Remove(1), values.len());
assert_eq!(remove, [Effect::Remove(1), Effect::Focus(Focus::Input)]);
```

Resolve each chip key at event time. A stale index can point to a different chip. Give the remove button a name such as “Remove Links” and send only `Remove`.

## Connect a combobox

Route arrow keys to the open list and typing to the field. A multiple-value `pattern::combobox` translates `Input::Chips` effects itself. Forward each input once.

| Input | Result |
| --- | --- |
| `Backspace` in an empty field | Remove the last value, or pass if there are none |
| `Chip` with Left or Right | Move to the adjacent chip or back to the input at an edge |
| `Chip` with Up or Down | Request previous or next list navigation, then focus the input |
| `Chip` with Return, Space or Type | Return focus to the input. The host handles text insertion |
| `Remove` | Remove the requested chip and focus the input |
