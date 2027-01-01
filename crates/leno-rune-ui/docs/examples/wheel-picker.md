Keep a `Model` for each wheel. `Model::on` returns `true` once per finished change. Put wheels that set one value together in a `WheelGroup`.

```rust
use leno_rune_ui::{WheelGroup, WheelPicker, theme, wheel_picker::Model};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Alarm {
    hour: Model,
    minute: Model,
    half: Model,
    saved: Option<[usize; 3]>,
}

impl Alarm {
    fn save(&mut self) {
        let wheels = [&self.hour, &self.minute, &self.half];
        self.saved = Some(wheels.map(|wheel| wheel.selected().unwrap_or_default()));
    }
}

fn view(alarm: &Alarm, _: &mut Cx<Alarm>) -> El {
    let theme = theme(false);
    let picker = WheelGroup::new(theme, "Alarm")
        .wheel(WheelPicker::new(theme, "Hour"), &alarm.hour, |alarm: &mut Alarm, event, tx| {
            if alarm.hour.on(event, tx) {
                alarm.save();
            }
        })
        .wheel(WheelPicker::new(theme, "Minute"), &alarm.minute, |alarm: &mut Alarm, event, tx| {
            if alarm.minute.on(event, tx) {
                alarm.save();
            }
        })
        .wheel(WheelPicker::new(theme, "AM or PM"), &alarm.half, |alarm: &mut Alarm, event, tx| {
            if alarm.half.on(event, tx) {
                alarm.save();
            }
        })
        .build::<Alarm>("alarm");
    col().w_full().padding(20.0).child(picker)
}

let two = |n: usize| format!("{n:02}");
let alarm = Alarm {
    hour: Model::new("hour", (1..=12).map(two), 6).looping(true),
    minute: Model::new("minute", (0..60).map(two), 30).looping(true),
    half: Model::new("half", ["AM", "PM"], 0),
    saved: None,
};
let mut app = Runtime::new(alarm, view, (260.0, 180.0), Env::default());
app.frame(0.0);

app.key(Key::Tab.into());
app.key(Key::Down.into());
app.frame(0.0);
assert_eq!(app.state.saved, Some([7, 30, 0]));
```

A wheel that `looping` lets go around needs more options than it shows. Build a `WheelPicker` by itself for a single wheel.

Use `Model::set_disabled_options` to skip options, and `Model::set_labels` when they change, such as the days of a month. To refuse an option, set the one from before with `Model::set_selected`.
