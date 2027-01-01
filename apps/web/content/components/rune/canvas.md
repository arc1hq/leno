## API reference

| Call | Effect |
| --- | --- |
| [`Canvas::new`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.new) | Takes the theme, a key and an accessible name. |
| [`items`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.items) | Sets the items from back to front. |
| [`Item::new`](./api/leno/pattern/canvas/struct.Item.html#method.new) | Takes a key, an accessible name and a rectangle on the canvas. |
| [`Item::resizable`](./api/leno/pattern/canvas/struct.Item.html#method.resizable) | Lets people resize an item within limits. `locked` keeps it where it is. |
| [`Item::port`](./api/leno/pattern/canvas/struct.Item.html#method.port) | Adds a point on a side where links start and end. |
| [`links`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.links) | Draws a curve between each pair of ports. |
| [`options`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.options) | Sets the grid, the guides, the bounds, the room around the items, or makes the canvas read-only. |
| [`background`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.background) | Shows `Dots` or stays `Plain`. |
| [`controls`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.controls) | Pass `false` to hide the zoom buttons. The keys still zoom. |
| [`build`](./api/leno_rune_ui/canvas/struct.Canvas.html#method.build) | Takes a `canvas::Model`, the content of an item and a handler for events. Pass each event to `Model::on`. |
| [`Model::fitted`](./api/leno_rune/canvas/struct.Model.html#method.fitted) | Starts with every item in view. `new` starts at 100%. |
| [`Model::on`](./api/leno_rune/canvas/struct.Model.html#method.on) | Takes the event with your items and the rule for links, and returns the changes that people ask for. Call `accept` once you apply them, or drop them to refuse. |
| [`Model::select`](./api/leno_rune/canvas/struct.Model.html#method.select) | Selects items from your app. `view().selection()` returns the selected ones. |

Your app keeps the items and the links. A change moves, resizes, links or deletes items. Linking two ports that are already linked is reported again, so you can remove the link.

Dragging the empty canvas selects the items it touches. Hold Space or use the middle button to move the view.

## Styling

The canvas fills its parent, so give the parent a size. Draw each item at its own size, and the canvas scales it. `style_item` restyles the cards. Sizes are in `metrics.canvas`.

## Accessibility

The canvas has one Tab stop, and Tab then goes to the controls inside the items. The arrow keys select the nearest item that way. Enter starts moving it, and Shift and Enter resizing it. Enter keeps the change and Escape undoes it. C starts a link, Delete removes the selection, and +, −, 0 and 1 zoom in, out, to 100% and to fit. Each change is announced.
