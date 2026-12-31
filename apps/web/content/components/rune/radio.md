## API reference

| Call | Effect |
| --- | --- |
| [`Controls::radio`](./api/leno_rune_ui/controls/struct.Controls.html#method.radio) | Calls the handler only when activating an unselected option. |
| [`disabled(true)`](./api/leno_rune_ui/controls/struct.Controls.html#method.disabled) | Skips the option during navigation. |
| [`radio_group`](./api/leno_rune_ui/radio/fn.radio_group.html) | Groups options in navigation order. |

[`radio::group`](./api/leno_rune/radio/fn.group.html) selects on focus. [`radio::in_toolbar`](./api/leno_rune/radio/fn.in_toolbar.html) delegates navigation to the toolbar.

## Styling

Use consistent density. The dot uses `on_accent` over `accent`. Unselected rings transition from `choice_edge` to `choice_hover`.

## Accessibility

Name the group and each option separately. The group has one Tab stop at the selected option.
