Your app keeps the events. Number the days any way you like, such as days since an epoch, and pass the ones to show. Each change arrives as a `Change` that you take or refuse with a reason, which a screen reader says.

```rust
use leno_rune_ui::{WeekView, theme, week_view::{Change, Day, Event, Model, Moment, Slot, Tone}};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Team {
    week: Model,
    events: Vec<(String, String, Slot)>,
}

impl Team {
    fn change(&mut self, change: &Change) -> Result<(), String> {
        match change {
            Change::Add(slot) => {
                let key = format!("event-{}", self.events.len());
                self.events.push((key, "New event".into(), *slot));
            }
            Change::Move(_, slot) if !slot.all_day && slot.start.minute < 480 => {
                return Err("The office opens at 8:00.".into());
            }
            Change::Move(key, slot) => {
                for event in self.events.iter_mut().filter(|event| event.0 == *key) {
                    event.2 = *slot;
                }
            }
            Change::Remove(key) => self.events.retain(|event| event.0 != *key),
        }
        Ok(())
    }
}

fn view(team: &Team, _: &mut Cx<Team>) -> El {
    let days = [("Mon 5", "Monday"), ("Tue 6", "Tuesday"), ("Wed 7", "Wednesday")];
    let days = (5..).zip(days).map(|(number, (label, name))| Day::new(number, label).name(name));
    let events = team.events.iter().map(|(key, title, slot)| {
        Event::new(key.as_str(), title.as_str(), *slot).tone(Tone::Info)
    });
    let week = WeekView::new(theme(false), "week", "Team calendar")
        .days(days)
        .events(events)
        .working_hours(9 * 60, 17 * 60)
        .now(Moment::new(6, 10 * 60 + 20))
        .on_change(|s: &mut Team, change, _| s.change(change))
        .on_open(|_, key, _| println!("Open {key}"))
        .build(&team.week, |s: &mut Team| &mut s.week);
    col().size(600.0, 400.0).child(week)
}

let review = Slot::new(Moment::new(5, 600), Moment::new(5, 660));
let events = vec![("review".into(), "Design review".into(), review)];
let team = Team { week: Model::new(), events };
let mut app = Runtime::new(team, view, (600.0, 400.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Text(" ".into()), Key::Right, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
assert_eq!(app.state.events[0].2.start, Moment::new(6, 600));
```

Times are minutes since midnight. An event may end on a later day and stays one event. `Slot::days` makes one for whole days, which goes in the row above the hours. People can move an event between that row and the hours. `step` sets what times snap to, and `time`, `label` and `words` put the texts in another language. `locked` keeps one event where it is and draws a lock beside its title. Call `Model::add` from a button to let the keyboard place a new event.
