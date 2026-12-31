## API reference

[`Controls::new(theme)`](./api/leno_rune_ui/controls/struct.Controls.html#method.new) builds buttons whose handlers receive `&mut S` and `&mut Tx`.

| Call | Effect |
| --- | --- |
| [`button`](./api/leno_rune_ui/controls/struct.Controls.html#method.button) | Binds a key, label and `ButtonKind` to an action. |
| [`button_with_icon`](./api/leno_rune_ui/controls/struct.Controls.html#method.button_with_icon) | Adds a decorative `&'static Icon`. |
| [`button_with_trailing_icon`](./api/leno_rune_ui/controls/struct.Controls.html#method.button_with_trailing_icon) | Places the icon after the label. |
| [`button_size`](./api/leno_rune_ui/controls/struct.Controls.html#method.button_size) | Overrides the size for buttons on this set of controls. |
| [`button_face`](./api/leno_rune_ui/controls/struct.Controls.html#method.button_face) | Leaves activation to the enclosing dialog or popup. |
| [`status`](./api/leno_rune_ui/controls/struct.Controls.html#method.status) | `Busy` blocks repeat presses while retaining focus. |

Pass custom content through [`raised`](./api/leno_rune_ui/button/fn.raised.html) and [`button::bind`](./api/leno_rune/button/fn.bind.html) with the same status.

## Styling

[`ButtonKind`](./api/leno_rune_ui/button/enum.ButtonKind.html) supports `Primary`, `Outline`, `Secondary`, `Ghost`, `Danger` and `Link`. Use `Trigger` for popup triggers. `Link` keeps button semantics.

`ButtonSize::Default` follows the view density. `Xs`, `Sm` and `Lg` select 24, 28 and 36 px heights. `Status::Busy` shows a spinner without resizing the button.

## Accessibility

The label names the button. `Disabled` removes it from the Tab order. `Unavailable` retains keyboard focus.
