## API reference

[`Controls::button_group`](./api/leno_rune_ui/controls/struct.Controls.html#method.button_group) joins independently keyed actions in iterator order.

| Call | Effect |
| --- | --- |
| [`button`](./api/leno_rune_ui/controls/struct.Controls.html#method.button) | Binds one segment to its own handler. |
| [`disabled`](./api/leno_rune_ui/controls/struct.Controls.html#method.disabled) | Blocks one segment or the entire row when applied to the group. |
| [`button::bind`](./api/leno_rune/button/fn.bind.html) | Binds a custom segment before grouping. |

## Styling

Match group and button density. The group rounds only the outer corners and insets focus rings. Presses preserve segment width.

## Accessibility

Name the group and each action. Every enabled button has its own Tab stop.
