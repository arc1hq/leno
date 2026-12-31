## API reference

| Call | Effect |
| --- | --- |
| [`Badge::new`](./api/leno_gpui_ui/badge/struct.Badge.html#method.new) | Takes the theme and the text. |
| [`Badge::kind`](./api/leno_gpui_ui/badge/struct.Badge.html#method.kind) | Sets `Primary`, `Secondary`, `Outline`, `Info`, `Success`, `Warning` or `Danger`. |
| [`Badge::icon`](./api/leno_gpui_ui/badge/struct.Badge.html#method.icon) | Places a decorative icon before the text. |
| [`Badge::build`](./api/leno_gpui_ui/badge/struct.Badge.html#method.build) | Returns the badge. |

## Styling

Status kinds pair a soft fill with an edge of the same hue. Style the returned element to change the badge.

## Accessibility

The badge reads as plain text. Say the status in words, since the color and icon are not announced.
