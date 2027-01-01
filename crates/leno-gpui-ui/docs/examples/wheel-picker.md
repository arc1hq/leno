Keep a `Model` for each wheel. `on_commit` runs once a wheel rests on a new option. Put wheels that set one value together in a `WheelGroup`.

```rust
use gpui::{App, Context, Window, prelude::*};
use leno_gpui_ui::{WheelGroup, WheelPicker, theme, wheel_picker::Model};

struct Alarm {
    hour: Model,
    minute: Model,
    half: Model,
    saved: Option<[usize; 3]>,
}

impl Alarm {
    fn new(cx: &App) -> Self {
        let two = |n: usize| format!("{n:02}");
        let alarm = Self {
            hour: Model::new("hour", (1..=12).map(two), 6, cx),
            minute: Model::new("minute", (0..60).map(two), 30, cx),
            half: Model::new("half", ["AM", "PM"], 0, cx),
            saved: None,
        };
        alarm.hour.set_looping(true);
        alarm.minute.set_looping(true);
        alarm
    }

    fn save(&mut self) {
        let wheels = [&self.hour, &self.minute, &self.half];
        self.saved = Some(wheels.map(|wheel| wheel.selected().unwrap_or_default()));
    }
}

impl Render for Alarm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(false);
        let wheel = |name: &'static str| {
            WheelPicker::new(theme, name).on_commit(cx.listener(|alarm, _: &usize, _, cx| {
                alarm.save();
                cx.notify();
            }))
        };
        WheelGroup::new(theme, "Alarm")
            .wheel(wheel("Hour"), &self.hour)
            .wheel(wheel("Minute"), &self.minute)
            .wheel(wheel("AM or PM"), &self.half)
            .build("alarm", window, cx)
    }
}
```

A wheel that `set_looping` lets go around needs more options than it shows. Build a `WheelPicker` by itself for a single wheel.

Use `Model::set_disabled_options` to skip options, and `Model::set_labels` when they change, such as the days of a month. `on_change` follows a drag. To refuse an option there, set the one from before with `Model::set_selected`.
