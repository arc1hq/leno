## API reference

[`Controls::checkbox`](./api/leno_rune_ui/controls/struct.Controls.html#method.checkbox) takes a key, label, checked state and handler.

| Value or call | Effect |
| --- | --- |
| `bool` | Proposes the opposite value. |
| [`Checked::Mixed`](./api/leno_rune_ui/checkbox/enum.Checked.html#variant.Mixed) | Proposes `true` on activation. |
| [`checkbox_group`](./api/leno_rune_ui/checkbox/fn.checkbox_group.html) | Stacks labeled checkboxes in a named group. |
| [`checkbox::Group`](./api/leno_rune/checkbox/struct.Group.html) | Tracks selection. Pass disabled values to `press_parent` to preserve them. |

## Styling

`compact(true)` shrinks the mark and label. The check and dash use `on_accent` over `accent`.

## Accessibility

[`checkbox::bind`](./api/leno_rune/checkbox/fn.bind.html) exposes mixed state. Each mark and its label share one focus target.
