Store the chosen key. Use it for a few short options that all fit in one row.

```rust
use leno_rune_ui::{SegmentedControl, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

fn view(range: &String, _: &mut Cx<String>) -> El {
    col().w_full().child(
        SegmentedControl::new(theme(false), "range", "Range")
            .option("day", "Day")
            .option("week", "Week")
            .option("month", "Month")
            .build(range, |range: &mut String, key, _| *range = key.to_owned()),
    )
}

let mut app = Runtime::new("week".into(), view, (300.0, 60.0), Env::default());
app.frame(0.0);
app.key(Key::Tab.into());
app.key(Key::Right.into());
app.frame(0.0);
assert_eq!(app.state, "month");
```
