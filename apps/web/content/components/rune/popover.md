## API reference

Persist [`Popup`](./api/leno_rune/popup/struct.Popup.html) in app state. Mount the trigger under [`overlay::root`](./api/leno_rune/overlay/fn.root.html).

| Call | Effect |
| --- | --- |
| [`popover(id)`](./api/leno_rune_ui/popover/fn.popover.html) | Centers the panel 4 logical pixels below the trigger. |
| [`placement`](./api/leno_rune/popup/struct.Popup.html#method.placement) | Sets preferred side, alignment and gap. Rune can flip to fit. |
| [`Panel::new`](./api/leno_rune_ui/panel/struct.Panel.html#method.new) | Takes the theme, trigger label, title, description and close label. |
| [`popover`](./api/leno_rune_ui/panel/struct.Panel.html#method.popover) | Binds the controller and its mutable accessor. |

## Styling

The panel is 248 logical pixels wide with 10 pixels of padding per side. `leading` decorates the trigger and `media` frames a title glyph.

## Accessibility

The title names the non-modal dialog. Closing restores trigger focus unless another control received the outside press.
