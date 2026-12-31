## API reference

| Call | Effect |
| --- | --- |
| [`Table::new`](./api/leno_gpui_ui/table/struct.Table.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Table::column`](./api/leno_gpui_ui/table/struct.Table.html#method.column) | Adds a column with a unique key and a title. |
| [`Table::column_end`](./api/leno_gpui_ui/table/struct.Table.html#method.column_end) | Adds a column aligned to the end, for numbers. |
| [`Table::share`](./api/leno_gpui_ui/table/struct.Table.html#method.share) | Makes a column wider or narrower than the others. |
| [`Table::sortable`](./api/leno_gpui_ui/table/struct.Table.html#method.sortable) | Lets people sort by the columns with these keys. |
| [`Table::selection`](./api/leno_gpui_ui/table/struct.Table.html#method.selection) | Selects nothing, whole rows or ranges of cells. |
| [`Table::row_key`](./api/leno_gpui_ui/table/struct.Table.html#method.row_key) | Identifies a row, so it stays picked when the order changes. |
| [`Table::draw_cell`](./api/leno_gpui_ui/table/struct.Table.html#method.draw_cell) | Draws a cell in place of its text. |
| [`Table::on_change`](./api/leno_gpui_ui/table/struct.Table.html#method.on_change) | Runs when the order or the selection changes. The table reports the order, and your app sorts the rows. Sorting drops picks that would point at other rows. |
| [`Table::build`](./api/leno_gpui_ui/table/struct.Table.html#method.build) | Takes the number of rows, a `table::Model` and the text of each cell. Selected cells copy as tab-separated text. |

[GPUI bindings](./api/leno_gpui/table/index.html)

## Styling

Rows sit on a `surface` panel below a header that stays in place. Give the parent a height to make the rows scroll. Sizes are in `metrics.table`.

## Accessibility

The table reports its full row and column counts, even though only visible rows are built. Sorted columns say their order.
