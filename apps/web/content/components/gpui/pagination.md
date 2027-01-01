## API reference

| Call | Effect |
| --- | --- |
| [`Pagination::new`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.new) | Takes the theme, a key and a name for what has pages, such as “Invoices”. |
| [`Pagination::siblings`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.siblings) | Sets how many pages show on each side of the current one. The default is 1. |
| [`Pagination::boundaries`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.boundaries) | Sets how many pages always show at each end. The default is 1. |
| [`Pagination::short`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.short) | Shows “Page 3 of 12” instead of the numbers, for a narrow place. |
| [`Pagination::words`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.words) | Replaces the English words. |
| [`Pagination::rtl`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.rtl) | Starts at the right. |
| [`Pagination::disabled`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.disabled) | Blocks every button. |
| [`Pagination::density`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.density) | Sets the density for this pagination. |
| [`Pagination::build`](./api/leno_gpui_ui/pagination/struct.Pagination.html#method.build) | Takes the page, a `Count` and a handler that receives the page to open. Pages count from 1. |

Pass `Count::Known` with the number of pages, which [`page_count`](./api/leno/pattern/pagination/fn.page_count.html) works out from the number of items. Pass `Count::Unknown` when you only know whether another page follows.

[GPUI bindings](./api/leno_gpui/pagination/index.html)

## Styling

The buttons follow the density. Every number is as wide as the largest one needs, so nothing moves while paging.

## Accessibility

The buttons are in a navigation landmark with the name you pass. The current page is marked, and with `short` a screen reader hears each new page. Use `words` for another language.
