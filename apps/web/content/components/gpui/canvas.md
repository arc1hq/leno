## API reference

| Call | Effect |
| --- | --- |
| [`Canvas::new`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Canvas::items`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.items) | Sets the items from back to front. |
| [`Item::new`](./api/leno/pattern/canvas/struct.Item.html#method.new) | Takes a key, an accessible name and a rectangle on the canvas. |
| [`Item::resizable`](./api/leno/pattern/canvas/struct.Item.html#method.resizable) | Lets people resize an item within limits. `locked` keeps it where it is. |
| [`Item::port`](./api/leno/pattern/canvas/struct.Item.html#method.port) | Adds a point on a side where links start and end. |
| [`Canvas::links`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.links) | Draws a curve between each pair of ports. |
| [`Canvas::joins`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.joins) | Decides whether a link may go from one port to another. |
| [`Canvas::options`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.options) | Sets the grid, the guides, the bounds, the room around the items, or makes the canvas read-only. |
| [`Canvas::background`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.background) | Shows `Dots` or stays `Plain`. |
| [`Canvas::controls`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.controls) | Pass `false` to hide the zoom buttons. The keys still zoom. |
| [`Canvas::on_change`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.on_change) | Receives each change. Apply it and return `true`, or return `false` to refuse it. |
| [`Canvas::build`](./api/leno_gpui_ui/canvas/struct.Canvas.html#method.build) | Takes a `canvas::Model` and the content of an item, which also receives the zoom. |
| [`Model::fitted`](./api/leno_gpui/canvas/struct.Canvas.html#method.fitted) | Starts with every item in view. `new` starts at 100%. |
| [`Model::select`](./api/leno_gpui/canvas/struct.Canvas.html#method.select) | Selects items from your app. `view().selection()` returns the selected ones. |
| [`Model::zoom`](./api/leno_gpui/canvas/struct.Canvas.html#method.zoom) | Zooms from your app, such as from a button. |

Your app keeps the items and the links. A change moves, resizes, links or deletes items. Linking two ports that are already linked is reported again, so you can remove the link.

Dragging the empty canvas selects the items it touches. Hold Space or use the middle button to move the view.

[GPUI bindings](./api/leno_gpui/canvas/index.html)

## Styling

The canvas fills its parent, so give the parent a size. GPUI does not scale elements: multiply the sizes in your content by the zoom. Text without a size of its own follows by itself. `style_item` restyles the cards. Sizes are in `metrics.canvas`.

## Accessibility

The canvas has one Tab stop, and Tab then goes to the controls inside the items. The arrow keys select the nearest item that way. Enter starts moving it, and Shift and Enter resizing it. Enter keeps the change and Escape undoes it. C starts a link, Delete removes the selection, and +, −, 0 and 1 zoom in, out, to 100% and to fit. Each change is announced.
