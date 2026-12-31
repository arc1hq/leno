## API reference

| Call | Effect |
| --- | --- |
| [`Separator::horizontal`](./api/leno_rune_ui/separator/struct.Separator.html#method.horizontal) | Fills the width of its parent. |
| [`Separator::vertical`](./api/leno_rune_ui/separator/struct.Separator.html#method.vertical) | Stretches to the height of its row. |
| [`build`](./api/leno_rune_ui/separator/struct.Separator.html#method.build) | Returns the line. |

## Styling

The line uses `border` and is `metrics.separator` thick. Add margins to the returned element.

## Accessibility

The line is a separator with an orientation. Rune does not pass it to assistive technology in the browser yet.
