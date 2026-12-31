# AsyncOptions

Debounce suggestion requests, ignore stale responses and retry failed pages.

## Start the request

`AsyncOptions<T, E>` stores items of type `T` and errors of type `E`. Process effects from construction and each call to `on`. The default debounce is 200 ms.

```rust
use leno::Ms;
use leno::behavior::async_options::{
    AsyncOptions, Effect, Input, Options, Reason, Status,
};

let (mut options, initial) = AsyncOptions::<&str>::new(Options::default());
assert!(initial.is_empty());

let edit = |text| Input::Query {
    text, reason: Reason::InputChange, composing: false,
};
options.on(edit("li"), Ms(0));
assert_eq!(options.state().status, Status::Loading);
assert_eq!(options.wake_at(), Some(Ms(200)));
let effects = options.on(Input::Wake, Ms(200));
let Effect::Load { id, query, page } = &effects[1] else {
    panic!("expected a load request");
};
assert_eq!((query.as_str(), *page), ("li", 0));

let replaced = options.on(edit("lin"), Ms(210));
assert!(replaced.contains(&Effect::Abort(*id)));
let late = Input::Complete(*id, Ok(vec!["Lime"].into()));
assert!(options.on(late, Ms(220)).is_empty());
assert!(options.state().items.is_empty());
```

Reschedule `wake_at()` after each input, even with zero debounce. On `Load`, start a task and return `Complete` to the originating model with the original ID. On `Abort`, cancel that task if possible.

## Load the next page

Page zero replaces the rows. Later pages append. Only a successful completion advances the page number. Use `Page::from(items)` for a final batch or set `has_more` when the server has another page.

```rust
use leno::Ms;
use leno::behavior::async_options::{AsyncOptions, Effect, Input, Options, Page};

let (mut list, initial) = AsyncOptions::<u32, &str>::new(Options {
    immediate: true,
    ..Options::default()
});
let Effect::Load { id, .. } = initial[1] else { panic!() };
let page = Page { items: vec![10, 11], has_more: true };
list.on(Input::Complete(id, Ok(page)), Ms(10));

let next = list.on(Input::LoadMore, Ms(20));
let Effect::Load { id, page: 1, .. } = next[1] else { panic!() };
list.on(Input::Complete(id, Err("offline")), Ms(30));
assert_eq!(list.state().items, [10, 11]);
let retry = list.on(Input::LoadMore, Ms(40));
assert!(matches!(retry[1], Effect::Load { page: 1, .. }));
```

## Connect the field and list

Ignore uncommitted text by passing `composing: true`. `InputChange`, `Imperative` and `ListNavigation` use the supplied text. `ItemPress` and `Close` request the empty query so a chosen label does not narrow the next list. Set `min_length` to suppress short queries. The threshold counts UTF-16 units after trimming, while the request retains the original query.

Render a loading state during both the pause and the request. Announce an empty result only once the request succeeds. Use `Matching::External` when the server filters items, then send `Event::RowsChanged` to the listbox when the rows change.

| API | Host action |
| --- | --- |
| `state`, `Effect::Changed` | Refresh rows, status, error and pagination controls |
| `wake_at`, `Input::Wake` | Schedule and deliver the next deadline |
| `Input::Reload` | Immediately request page zero if the query meets the threshold |
| `Input::LoadMore` | Request another page when one is available and the model is idle or has failed |
| `Input::Cancel` | Stop waiting and abort the active request, keeping existing items |
