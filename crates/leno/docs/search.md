# Search

Debounce text queries while keeping the last accepted results visible.

Reach for this when your own search field sends each query to a server. For a list of options that loads as people type, use [`AsyncOptions`](crate::behavior::async_options).

## Schedule the latest query

`typed` trims the query and returns an absolute deadline. Replace the host timer on each edit. When it fires, call `follow` with the current clock and compare `asked()` with the last request you sent.

```rust
use leno::{Ms, behavior::search::Search};

let mut query = Search::default();
assert_eq!(query.typed(Ms(0), " li "), Some(Ms(200)));
assert_eq!(query.typed(Ms(80), "links"), Some(Ms(280)));

query.follow(Ms(200));
assert_eq!(query.text(), "links");
assert_eq!(query.asked(), "");
query.follow(Ms(280));
assert_eq!(query.asked(), "links");
assert_eq!(query.shown(), "");
query.landed();
assert_eq!(query.shown(), "links");
```

Send committed edits only. Keep whitespace, caret and intermediate composition text in the editor.

## Cancel an edit or clear the query

Returning to the last requested text cancels the deadline. Clearing bypasses the timer, so refresh unfiltered rows immediately.

```rust
use leno::{Ms, behavior::search::{Escape, Search, escape}};

let mut query = Search::with_pause(Ms(100));
query.typed(Ms(0), "report");
query.follow(Ms(100));
query.landed();
query.typed(Ms(120), "reports");
assert_eq!(query.typed(Ms(130), "report"), None);
assert!(!query.pausing());

assert_eq!(escape(query.text()), Escape::Clear);
query.typed(Ms(140), "");
assert_eq!(query.asked(), "");
assert_eq!(query.shown(), "report");
assert_eq!(escape(query.text()), Escape::Leave);
```

## Accept a result

Call `landed` only for accepted results. It copies the current query and cannot identify stale responses. Track request generations for overlapping loads. Use `async_options::AsyncOptions` for pagination and cancellation without adding a second debounce timer.

| API | Role |
| --- | --- |
| `Search::default`, `with_pause` | Wait 200 ms by default or choose a duration |
| `text`, `asked`, `shown` | Read trimmed input, requested query and displayed query |
| `pausing`, `due`, `follow` | Drive the delay with a monotonic clock |
| `escape` | Clear nonempty text on the first Escape, leave on the next |
