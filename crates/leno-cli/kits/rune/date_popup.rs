// SPDX-License-Identifier: MIT-0

//! A calendar in a popover, for any control that holds a date.

use super::button::{ButtonKind, raised};
use super::calendar::{self, Calendar, Options, Status, Value};
use super::controls::ButtonSize;
use super::list_row::LIST_GAP;
use super::popup::{anchored_on, surface};
use super::style::{Theme, label};
use super::theme::SPACE;
use leno_rune::{Reason, button, calendar::grid_key, popover, popup::Popup};
use rune::{Align, El, ScrollSpec, Side, Tx, col, row};

/// A date or a range that one press picks, such as the last seven days.
#[derive(Clone, Debug)]
pub struct Preset {
    label: String,
    value: Value,
}

impl Preset {
    pub fn new(label: impl Into<String>, value: Value) -> Self {
        Self {
            label: label.into(),
            value,
        }
    }
}

/// What people did. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The button that opens the calendar was pressed.
    Trigger,
    Calendar(calendar::Event),
    Preset(Value),
    Clear,
}

/// The value, the calendar and whether it is open.
#[derive(Clone, Debug)]
pub struct Model {
    pub(crate) popup: Popup,
    calendar: calendar::Model,
}

/// The same options for the calendar inside. A press on the selected day closes the
/// popup instead of clearing it.
fn inner<'a>(options: &Options<'a>, value: &Value) -> Options<'a> {
    let mut options = *options;
    options.rules.required |= !matches!(value, Value::Multiple(_));
    options
}

impl Model {
    /// Pass the same options to every call.
    pub fn new(value: Value, options: &Options<'_>) -> Self {
        let id = options.id;
        let popup = popover::new(format!("{id}-popup"))
            .triggered_by(id)
            .anchored_to(format!("{id}-box"))
            .initial_focus(grid_key(&calendar_id(id)))
            .placement(Side::Bottom, Align::Start, LIST_GAP);
        Self {
            popup,
            calendar: calendar::Model::new(value, &options.rules),
        }
    }

    pub fn value(&self) -> &Value {
        self.calendar.value()
    }

    pub fn set_value(&mut self, value: Value) {
        self.calendar.set_value(value);
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Focus goes to the field once the calendar closes.
    pub fn open(&mut self, options: &Options<'_>, tx: &mut Tx) {
        self.calendar.restart(&options.rules);
        self.popup.open(tx);
    }

    /// Close it with the field that gets disabled.
    pub fn close(&mut self, tx: &mut Tx) {
        self.popup.close(Reason::Imperative, tx);
    }

    /// The calendar inside, to show a month.
    pub fn calendar(&mut self) -> &mut calendar::Model {
        &mut self.calendar
    }

    /// Returns whether the value changed. Put the last one back with
    /// [`set_value`](Self::set_value) to refuse it.
    pub fn on(&mut self, event: Event, options: &Options<'_>, tx: &mut Tx) -> bool {
        let before = self.value().clone();
        match event {
            Event::Trigger => {
                if self.is_open() {
                    self.calendar.restart(&options.rules);
                }
            }
            Event::Calendar(event) => {
                let id = calendar_id(options.id);
                let options = Options {
                    id: &id,
                    ..inner(options, &before)
                };
                if self.calendar.input(event, &options, tx).picked {
                    self.popup.close(Reason::ItemPress, tx);
                }
            }
            Event::Preset(value) => {
                if options.rules.allow(&value) {
                    self.set_value(value);
                    self.popup.close(Reason::ItemPress, tx);
                }
            }
            Event::Clear => {
                self.set_value(match before {
                    Value::Single(_) => Value::Single(None),
                    Value::Multiple(_) => Value::Multiple(Vec::new()),
                    Value::Range(_) => Value::Range(None),
                });
                // The button goes away with the value.
                tx.focus(options.id, tx.by_keys());
            }
        }
        *self.value() != before
    }
}

fn calendar_id(id: &str) -> String {
    format!("{id}-calendar")
}

/// The options of the calendar inside, such as week numbers.
pub(crate) type Adjust<'a> = &'a dyn Fn(Calendar<'_>) -> Calendar<'_>;

/// What floats below the control: the presets and the calendar.
pub(crate) struct DatePopup<'a> {
    pub theme: Theme,
    pub name: &'a str,
    pub options: &'a Options<'a>,
    pub presets: &'a [Preset],
    pub adjust: Option<Adjust<'a>>,
}

impl DatePopup<'_> {
    /// Draw it beside the element with the key `{id}-box`, while it is open. Something
    /// in that element opens it, such as a button from [`Popup::trigger`].
    pub fn build<S: 'static>(
        &self,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> Option<El> {
        if !model.is_open() {
            return None;
        }
        let t = self.theme;
        let id = calendar_id(self.options.id);
        let options = Options {
            id: &id,
            ..inner(self.options, model.value())
        };
        let calendar = Calendar::new(t, self.name, &options);
        let calendar = match self.adjust {
            Some(adjust) => adjust(calendar),
            None => calendar,
        };
        let calendar = calendar.build(&model.calendar, {
            let send = send.clone();
            move |s: &mut S, event, tx: &mut Tx| send(s, Event::Calendar(event), tx)
        });
        let presets = (!self.presets.is_empty()).then(|| {
            let presets = self.presets.iter().enumerate();
            col()
                .gap(SPACE.tight)
                .padding(SPACE.stack)
                .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
                .children(presets.map(|(at, preset)| self.preset(at, preset, model, &send)))
        });
        let body = row()
            .key(format!("{}-body", model.popup.id()))
            .min_h(0.0)
            .shrink()
            .scroll(ScrollSpec::default())
            .children(presets)
            .child(calendar);
        let panel = anchored_on(
            surface(t),
            model.popup.id(),
            Side::Bottom,
            Align::Start,
            t.motion_scale(),
        )
        .label(self.name)
        .child(body);
        let popup = &model.popup;
        Some(popup.surface(panel, move |s: &mut S| &mut bind(s).popup))
    }

    fn preset<S: 'static>(
        &self,
        at: usize,
        preset: &Preset,
        model: &Model,
        send: &(impl Fn(&mut S, Event, &mut Tx) + Clone + 'static),
    ) -> El {
        let t = self.theme;
        let current = preset.value == *model.value();
        let status = if self.options.rules.allow(&preset.value) {
            Status::Enabled
        } else {
            Status::Unavailable
        };
        let size = ButtonSize::Sm.metrics(&t);
        let face = row()
            .key(format!("{}-preset-{at}", model.popup.id()))
            .label(&preset.label)
            .center_y()
            .h(size.height)
            .px(size.padding)
            .radius(size.radius)
            .child(label(&preset.label, size.font, t.ink).a11y_hidden());
        let (value, send) = (preset.value.clone(), send.clone());
        let mut face = raised(face, t, ButtonKind::Ghost, status);
        if current {
            face = face.fill(t.item_highlight);
        }
        button::bind(face, status, move |s: &mut S, tx| {
            send(s, Event::Preset(value.clone()), tx);
        })
        .checked(current)
    }
}
