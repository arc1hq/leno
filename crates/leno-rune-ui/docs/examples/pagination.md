The buttons stay in place while paging. Pages count from 1.

```rust
use leno_rune_ui::{Pagination, pagination::{Count, page_count}, theme};
use rune::El;

struct Invoices {
    page: usize,
    total: usize,
}

fn pages(invoices: &Invoices) -> El {
    let count = Count::Known(page_count(invoices.total, 20));
    Pagination::new(theme(false), "pages", "Invoices")
        .build(invoices.page, count, |s: &mut Invoices, page, _| s.page = page)
}

let _ = pages(&Invoices { page: 1, total: 240 });
```

Pass `Count::Unknown` when you only know whether another page follows. `short` shows “Page 3 of 12” instead of the numbers.
