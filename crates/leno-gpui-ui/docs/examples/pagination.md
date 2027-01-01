The buttons stay in place while paging. Pages count from 1.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Pagination, pagination::{Count, page_count}, theme};

struct Invoices {
    page: usize,
    total: usize,
}

impl Render for Invoices {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let go = cx.listener(|invoices, page: &usize, _, cx| {
            invoices.page = *page;
            cx.notify();
        });
        let count = Count::Known(page_count(self.total, 20));
        Pagination::new(theme(false), "pages", "Invoices")
            .build(self.page, count, go, window, cx)
    }
}
```

Pass `Count::Unknown` when you only know whether another page follows. `short` shows “Page 3 of 12” instead of the numbers.
