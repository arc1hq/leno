# Week

Days side by side, with events that can run over midnight.

## Move an event past midnight

The whole view is one long [track](crate::behavior::spans) of minutes that is folded into a column for each day, so an event from Monday night to Tuesday morning stays one event. Whole-day events lie on a track of their own. Both tracks go on one [board](crate::behavior::spans::board), where people can move an event from one to the other. In the hours it then lasts as long as a new one.

```rust
use leno::pattern::week::{Change, Moment, Slot, Week, describe};
use leno::behavior::spans::{self, Action, Reason};

// Monday to Friday. Day numbers can come from any date library.
let week = Week::new(20_457..=20_461);
let deploy = Slot::new(Moment::new(20_457, 1380), Moment::new(20_458, 60));
let mut span = week.span("deploy", &deploy, false).unwrap();
assert_eq!((span.start, span.end), (1380., 1500.));

// People drag it one day further.
span.start += 1440.;
span.end += 1440.;
let change = spans::Change { span, action: Action::Move, reason: Reason::Drag };
let moved = Slot::new(Moment::new(20_458, 1380), Moment::new(20_459, 60));
assert_eq!(
    week.change(&change, Some(&deploy)),
    Change::Move("deploy".into(), moved),
);

let days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"];
let name = |day: i32| days.get(usize::try_from(day - 20_457).ok()?).map(ToString::to_string);
let time = |minute: u16| format!("{}:{:02}", minute / 60, minute % 60);
assert_eq!(describe(&moved, name, time), "Tuesday 23:00 to Wednesday 1:00");
```

## Leave days out

A view can leave days out. An event that runs over them keeps its full length when it moves.
