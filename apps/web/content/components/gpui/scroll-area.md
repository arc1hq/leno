## API reference

| Call | Effect |
| --- | --- |
| [`ScrollArea::new`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.new) | Takes the theme. |
| [`ScrollArea::axis`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.axis) | Scrolls vertically, horizontally or both ways. |
| [`ScrollArea::fade`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.fade) | Pass `false` to stop fading the edges that hide more content. |
| [`ScrollArea::fade_into`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.fade_into) | Names the color behind the area, when it is not `bg`. |
| [`ScrollArea::radius`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.radius) | Rounds the fades to match the box around the area. |
| [`ScrollArea::label`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.label) | Names the area for assistive technology. |
| [`ScrollArea::style_thumb`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.style_thumb) | Restyles the thumbs. |
| [`ScrollArea::build`](./api/leno_gpui_ui/scroll_area/struct.ScrollArea.html#method.build) | Takes a `scroll_area::Model` stored in the view, and the content. The model carries the ID. |

[GPUI bindings](./api/leno_gpui/scroll_area/index.html)

## Styling

The area fills its parent, so give the parent a size. Thumbs use `scroll_thumb` and show during hover and scrolling.

## Accessibility

The area takes a Tab stop only while its content overflows. Name it so people know what they are scrolling.
