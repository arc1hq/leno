## API reference

| Call | Effect |
| --- | --- |
| [`Controls::switch`](./api/leno_rune_ui/controls/struct.Controls.html#method.switch) | Binds a key, label, current value and handler. |
| [`status`](./api/leno_rune_ui/controls/struct.Controls.html#method.status) | `ReadOnly` blocks changes while retaining focus. |
| [`disabled(true)`](./api/leno_rune_ui/controls/struct.Controls.html#method.disabled) | Blocks changes and removes keyboard focus. |
| [`switch::bind`](./api/leno_rune/switch/fn.bind.html) | Binds a custom track. |

## Styling

The track uses `well` when off and `accent` when on. `compact(true)` shrinks the track and thumb. Use `.items_start()` on the parent column to limit row width.

## Accessibility

Keep the label stable. The switch reports its state separately. Clicking the label also toggles it.
