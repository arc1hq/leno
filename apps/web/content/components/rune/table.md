## API reference

| Call | Effect |
| --- | --- |
| [`Table::new`](./api/leno_rune_ui/table/struct.Table.html#method.new) | Takes the theme, a key and an accessible name. |
| [`column`](./api/leno_rune_ui/table/struct.Table.html#method.column) | Adds a column with a unique key and a title. |
| [`column_end`](./api/leno_rune_ui/table/struct.Table.html#method.column_end) | Adds a column aligned to the end, for numbers. |
| [`share`](./api/leno_rune_ui/table/struct.Table.html#method.share) | Makes a column wider or narrower than the others. |
| [`sortable`](./api/leno_rune_ui/table/struct.Table.html#method.sortable) | Lets people sort by the columns with these keys. |
| [`selection`](./api/leno_rune_ui/table/struct.Table.html#method.selection) | Selects nothing, whole rows or ranges of cells. |
| [`row_key`](./api/leno_rune_ui/table/struct.Table.html#method.row_key) | Identifies a row, so it stays picked when the order changes. |
| [`draw_cell`](./api/leno_rune_ui/table/struct.Table.html#method.draw_cell) | Draws a cell in place of its text. |
| [`build`](./api/leno_rune_ui/table/struct.Table.html#method.build) | Takes the number of rows, a `table::Model`, the text of each cell, where the model is kept and a handler for changes. |

The table reports the chosen order, and your app sorts the rows. Sorting drops picks that would point at other rows, and the table reports that too. Selected cells copy as tab-separated text.

## Styling

Rows sit on a `surface` panel below a header that stays in place. Give the parent a height to make the rows scroll. Sizes are in `metrics.table`.

## Accessibility

The table reports its full row and column counts, even though only visible rows are built. Sorted columns say their order.
