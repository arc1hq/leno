## API reference

| Call | Effect |
| --- | --- |
| [`ScrollArea::new`](./api/leno_rune_ui/scroll_area/struct.ScrollArea.html#method.new) | Takes the theme. |
| [`axis`](./api/leno_rune_ui/scroll_area/struct.ScrollArea.html#method.axis) | Scrolls vertically, horizontally or both ways. |
| [`fade`](./api/leno_rune_ui/scroll_area/struct.ScrollArea.html#method.fade) | Pass `false` to stop fading the edges that hide more content. |
| [`label`](./api/leno_rune_ui/scroll_area/struct.ScrollArea.html#method.label) | Names the area for assistive technology. |
| [`style_thumb`](./api/leno_rune_ui/scroll_area/struct.ScrollArea.html#method.style_thumb) | Restyles the thumbs. |
| [`build`](./api/leno_rune_ui/scroll_area/struct.ScrollArea.html#method.build) | Takes a `scroll_area::Model` stored in the view, and the content. |

[Core pattern](./api/leno/pattern/scroll_area/index.html)

## Styling

The area fills its parent, so give the parent a size. Thumbs use `scroll_thumb` and show during hover and scrolling.

## Accessibility

The area takes a Tab stop only while its content overflows. Name it so people know what they are scrolling.
