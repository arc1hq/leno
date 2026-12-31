# Cell range

Extend a rectangular cell selection while keeping focus on its origin.

## Extend from the active cell

Pass the full sheet dimensions, including offscreen cells. `cell_range::Selection` uses zero-based row and column indices. Focus sets the origin. Shift plus an arrow moves the opposite corner.

```rust
use leno::behavior::cell_range::{Cell, Effect, Input, Selection};
use leno::behavior::grid::Nav;

let mut sheet = Selection::new(8, 6);
let start = Cell::new(1, 2);
sheet.on(Input::Focus(start));
sheet.on(Input::Extend { nav: Nav::Right, edge: false });
let effects = sheet.on(Input::Extend { nav: Nav::Down, edge: true });

assert_eq!(sheet.active(), Some(start));
assert!(sheet.contains(Cell::new(5, 3)));
assert!(effects.contains(&Effect::Reveal(Cell::new(7, 3))));
```

Scroll on `Reveal` and move focus only on `Focus`. Handle range gestures before passing ordinary navigation to `GridFocus`.

## Draw a range in either direction

The anchor and end preserve the direction of the gesture. Use `bounds()` for the normalized inclusive rectangle. Pass a cell to `edges` to draw just the perimeter. Keep the active cell visible when no multi-cell border is present.

On pointer down, send `Press` with the Shift state. Hit-test in the host, send `Drag` when the hovered cell changes, and finish with `Release`. On a data reorder, decide whether to keep coordinates or restore a selection by your own row IDs.

## Copy values

Read text from the data model. A virtual cell may have no element to inspect. The clipboard helpers preserve embedded tabs, newlines and quotes.

```rust
use leno::behavior::cell_range::{cells_to_text, text_to_cells};

let rows = [["task", "notes"], ["Review", "Owner\tAlex\nDue Friday"]];
let text = cells_to_text(&rows);
assert_eq!(text_to_cells(&text), rows);
```

Apply paste limits and validate column types before mutating the sheet. An empty input parses as one empty cell. A terminal line break acts as a row separator.

## API reference

| Operation | Host responsibility |
| --- | --- |
| `resize` | Update logical dimensions when data changes. |
| `select_rows`, `select_columns`, `select_all` | Route header and bulk actions. |
| `by_cell_range` | Update changed cell decorations between two ranges. |
| `text` | Supply a value for every cell in the selected bounds. |
| `Effect::Announce` | Send the bounds message to the accessibility channel. |
