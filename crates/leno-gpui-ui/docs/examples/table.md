Only the visible rows are built, so pass how many there are and a function from a cell to its text. The model holds the sort. Sort your rows by it before you build.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{Table, table::{Model, Selection}, theme};

struct Billing {
    table: Model,
    invoices: Vec<(&'static str, u32)>,
}

impl Billing {
    fn new(cx: &App) -> Self {
        Self { table: Model::new(cx), invoices: vec![("Northwind", 380), ("Atlas Maps", 2150)] }
    }
}

impl Render for Billing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = self.invoices.clone();
        let sort = self.table.sort();
        match sort.column().map(AsRef::as_ref) {
            Some("customer") => rows.sort_by(|a, b| sort.apply(a.0.cmp(b.0))),
            Some(_) => rows.sort_by(|a, b| sort.apply(a.1.cmp(&b.1))),
            None => {}
        }
        let table = Table::new(theme(false), "invoices", "Invoices")
            .column("customer", "Customer")
            .column_end("amount", "Amount")
            .sortable(&["customer", "amount"])
            .selection(Selection::Cell)
            .build(rows.len(), &self.table, move |cell| {
                let Some((customer, amount)) = rows.get(cell.row) else {
                    return "".into();
                };
                match cell.col {
                    0 => (*customer).into(),
                    _ => format!("${amount}").into(),
                }
            }, window, cx);

        div().w(px(400.)).h(px(200.)).child(table)
    }
}
```

`Selection::Cell` selects a range of cells that ⌘C, or Ctrl+C, copies. `Selection::Row` picks whole rows. Give each row a key with `row_key`, so that the picked ones survive a new order. `draw_cell` replaces the text of a cell with an element.
