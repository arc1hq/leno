Only the visible rows are built, so pass how many there are and a function from a cell to its text. The model holds the order. Sort your rows when `Change::Sort` arrives.

```rust
use leno_rune_ui::{Table, table::{Change, Model, Selection}, theme};
use rune::{Cx, El, Env, Runtime, col};

struct Billing {
    table: Model,
    invoices: Vec<(&'static str, u32)>,
}

impl Billing {
    fn sort(&mut self) {
        let sort = self.table.sort();
        match sort.column().map(String::as_str) {
            Some("customer") => self.invoices.sort_by(|a, b| sort.apply(a.0.cmp(b.0))),
            Some(_) => self.invoices.sort_by(|a, b| sort.apply(a.1.cmp(&b.1))),
            None => {}
        }
    }
}

fn view(billing: &Billing, _: &mut Cx<Billing>) -> El {
    let table = Table::new(theme(false), "invoices", "Invoices")
        .column("customer", "Customer")
        .column_end("amount", "Amount")
        .sortable(&["customer", "amount"])
        .selection(Selection::Cell)
        .build(
            billing.invoices.len(),
            &billing.table,
            |s: &Billing, cell| match (s.invoices.get(cell.row), cell.col) {
                (Some((customer, _)), 0) => (*customer).to_owned(),
                (Some((_, amount)), _) => format!("${amount}"),
                (None, _) => String::new(),
            },
            |s: &mut Billing| &mut s.table,
            |s, change, _| {
                if change == Change::Sort {
                    s.sort();
                }
            },
        );
    col().size(400.0, 200.0).child(table)
}

let invoices = vec![("Northwind", 380), ("Atlas Maps", 2150)];
let billing = Billing { table: Model::new(), invoices };
let mut app = Runtime::new(billing, view, (400.0, 200.0), Env::default());
app.frame(0.0);
app.click("invoices-sort-customer");
app.frame(0.0);
assert_eq!(app.state.invoices[0].0, "Atlas Maps");
```

`Selection::Cell` selects a range of cells that ⌘C, or Ctrl+C, copies. `Selection::Row` picks whole rows. Give each row a key with `row_key`, so that the picked ones survive a new order. `draw_cell` replaces the text of a cell with an element.
