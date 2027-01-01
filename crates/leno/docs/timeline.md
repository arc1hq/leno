# Timeline

Place headings and lines between dated events.

`places` takes the heading of each event, in the order they are shown, and returns one `Place` per event. A heading shows once for the events in a row that share it. The line stops before the next heading.

```rust
use leno::pattern::timeline::{Line, places};

let places = places([Some("Today"), None, Some("Yesterday")], false);
assert!(places[0].heading);
assert_eq!(places[0].line, Line::Solid);
assert!(!places[1].heading);
assert_eq!(places[1].line, Line::None);
assert!(places[2].heading);
```

Format dates in the application, which knows the language and the time zone.

## End with something that has not happened

Pass `pending` when the last event is still to come. The line into it becomes `Line::Pending`, so it can look different from the lines between past events.

```rust
use leno::pattern::timeline::{Line, places};

let places = places([None::<&str>; 3], true);
assert_eq!(places[0].line, Line::Solid);
assert_eq!(places[1].line, Line::Pending);
```
