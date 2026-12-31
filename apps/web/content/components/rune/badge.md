## API reference

| Call | Effect |
| --- | --- |
| [`Badge::new`](./api/leno_rune_ui/badge/struct.Badge.html#method.new) | Takes the theme and the text. |
| [`kind`](./api/leno_rune_ui/badge/struct.Badge.html#method.kind) | Sets `Primary`, `Secondary`, `Outline`, `Info`, `Success`, `Warning` or `Danger`. |
| [`icon`](./api/leno_rune_ui/badge/struct.Badge.html#method.icon) | Places a decorative icon before the text. |
| [`build`](./api/leno_rune_ui/badge/struct.Badge.html#method.build) | Returns the badge. |

## Styling

Status kinds pair a soft fill with an edge of the same hue. Use `style_label` and `style_icon` to restyle the parts.

## Accessibility

The badge reads as plain text. Say the status in words, since the color and icon are not announced.
