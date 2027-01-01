## API reference

| Call | Effect |
| --- | --- |
| [`Sortable::new`](./api/leno_gpui_ui/sortable/struct.Sortable.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Sortable::orientation`](./api/leno_gpui_ui/sortable/struct.Sortable.html#method.orientation) | Lays the items out in a column, a row or a grid. Give the items of a grid a width with `style_row`. |
| [`Sortable::handle`](./api/leno_gpui_ui/sortable/struct.Sortable.html#method.handle) | Pass `false` to remove the handles and let people drag the whole item. |
| [`Sortable::group`](./api/leno_gpui_ui/sortable/struct.Sortable.html#method.group) | Moves these items together when one of them is picked up, such as the selected ones. |
| [`Sortable::rtl`](./api/leno_gpui_ui/sortable/struct.Sortable.html#method.rtl) | Starts from the right and swaps Left and Right. |
| [`Sortable::build`](./api/leno_gpui_ui/sortable/struct.Sortable.html#method.build) | Takes the items, a `sortable::Model`, the content of an item and a `Handler` for drops. |
| [`Item::disabled`](./api/leno_gpui/reorder/struct.Item.html#method.disabled) | Keeps people from picking up an item. |
| [`Handler::accept`](./api/leno_gpui/reorder/struct.Handler.html#method.accept) | Refuses a drop when it returns `false`. |
| [`sort_to`](./api/leno_gpui/reorder/fn.sort_to.html) | Puts your own data in the new order. |

Your app keeps the items. They go back after a drop unless you save the new order.

[GPUI bindings](./api/leno_gpui/reorder/index.html)

## Styling

Items have a `surface` fill and lift while they move. Keep an item the same size while it is held. The list fills its parent’s width and scrolls when the parent has a height. `style_row` restyles every item.

## Accessibility

The list has one Tab stop, and the arrow keys go from item to item. Space picks up an item, the arrows move it, Space or Enter drops it and Escape puts it back. Each new position is announced.
