# Group

Share a hover delay so adjacent tooltips open immediately after the first.

## Switch between controls

Create one `Group` per set of related triggers. Check `delay` on entry and call `open` only when the hint appears. A canceled hover should leave the delay intact.

```rust
use leno::Ms;
use leno::behavior::group::Group;

let mut hints = Group::new();
let wait = Ms(600);
assert_eq!(hints.delay(Ms(0), wait), wait);
assert!(!hints.open("copy", Ms(600)).instant);
assert_eq!(hints.delay(Ms(710), wait), Ms::ZERO);

let change = hints.open("paste", Ms(710));
assert_eq!(change.replaces, Some("copy"));
assert!(change.instant);
hints.close(&"copy", Ms(740));
assert_eq!(hints.open_member(), Some(&"paste"));
```

Use `replaces` to hide the previous hint. Pass its original key to late close callbacks to preserve the new hint. Reopening the same key returns no replacement.

## Cross an empty gap

After leaving all triggers, hints open immediately until `TIMEOUT` expires. At 400 ms the normal delay resumes.

```rust
use leno::Ms;
use leno::behavior::group::{Group, TIMEOUT};

let mut hints = Group::new();
hints.open(1, Ms(0));
hints.close(&1, Ms(100));
assert!(hints.instant(Ms(120)));
assert!(!hints.instant(Ms(100).after(TIMEOUT)));
```

## Connect to hover

Pass `group.instant(now)` as `Seen::instant` to `Hover`. Schedule wakes from `Hover`. Use separate groups for unrelated toolbars.

| API | Result |
| --- | --- |
| `open_member()` | The current key, or `None` during the gap. |
| `instant(now)` | Whether a member is open or closed recently. |
| `delay(now, normal)` | Zero when immediate opening applies, otherwise `normal`. |
| `open(key, now)` | Update membership and return a `Join` with timing and replacement information. |
| `close(&key, now)` | Start the gap only if this key is current. |
