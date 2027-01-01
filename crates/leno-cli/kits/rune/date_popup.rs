// SPDX-License-Identifier: MIT-0

//! A calendar in a popover, for any control that holds a date.

use super::button::{ButtonKind, raised};
use super::calendar::{self, Calendar, Options, Status, Value};
use super::controls::ButtonSize;
use super::date_typed::Typed;
use super::list_row::LIST_GAP;
use super::popup::{anchored_on, surface};
use super::segments::End;
use super::style::{Theme, label, text_style};
use super::theme::SPACE;
use leno_rune::date_field::{self, Format};
use leno_rune::{Reason, button, calendar::grid_key, popover, popup::Popup};
use rune::{Align, El, ScrollSpec, Side, Tx, col, row};

/// What Rune keeps free between a popup and the edge of the window.
const MARGIN: f32 = 8.0;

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
    /// Alt and the down arrow were pressed in a field.
    Open,
    /// The start or the end was typed into. A single date is the start.
    Typed(End, date_field::Event),
    Calendar(calendar::Event),
    Preset(Value),
    Clear,
}

/// The value, the calendar and whether it is open.
#[derive(Clone, Debug)]
pub struct Model {
    pub(crate) popup: Popup,
    calendar: calendar::Model,
    pub(crate) typed: Typed,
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
            typed: Typed::new(),
        }
    }

    /// Let people type the date as well, in the order of this format. A range gets a
    /// start and an end. Several dates, and a format with a time, keep the button.
    ///
    /// A date that the rules do not allow stays in the field with its reason, and the
    /// value is empty until it is right.
    #[must_use]
    pub fn typed(mut self, format: &Format) -> Self {
        self.typed.show(format, self.calendar.value());
        if self.typed.used {
            let id = self.popup.trigger_id().to_owned();
            self.popup = self
                .popup
                .triggered_by(format!("{id}-open"))
                .anchored_to(format!("{id}-field"));
        }
        self
    }

    pub fn value(&self) -> &Value {
        self.calendar.value()
    }

    /// A typed date that is unfinished or not allowed goes as well.
    pub fn set_value(&mut self, value: Value) {
        self.calendar.set_value(value);
        self.fill();
    }

    fn fill(&mut self) {
        self.typed.fill(self.calendar.value());
    }

    /// Start over on the value, or on a typed date that is not allowed.
    fn restart(&mut self, options: &Options<'_>) {
        self.calendar.restart(&options.rules);
        let typed = self.typed.date();
        if let Some(date) = typed.filter(|_| self.value().is_empty()) {
            self.calendar.reveal(date, &options.rules);
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Focus goes to the field once the calendar closes.
    pub fn open(&mut self, options: &Options<'_>, tx: &mut Tx) {
        self.restart(options);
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
                    self.popup.return_focus_to(None);
                    self.restart(options);
                }
            }
            Event::Open => {
                if !self.is_open() {
                    let part = tx.focused().map(str::to_owned);
                    self.popup.return_focus_to(part);
                    self.open(options, tx);
                }
            }
            Event::Typed(_, date_field::Event::Change(date)) => {
                if let Some(date) = date.and_then(date_field::Value::date) {
                    self.calendar.reveal(date, &options.rules);
                }
                self.calendar.set_value(self.typed.value(&options.rules));
            }
            Event::Typed(..) => {}
            Event::Calendar(event) => {
                let id = calendar_id(options.id);
                let options = Options {
                    id: &id,
                    ..inner(options, &before)
                };
                let outcome = self.calendar.input(event, &options, tx);
                if outcome.changed {
                    self.fill();
                }
                if outcome.picked {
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
        let days = calendar.full_width();
        let room = rune::memo::window_width().map_or(f32::INFINITY, |width| width - 2.0 * MARGIN);
        let above = self.presets_width() + days > room;
        let calendar = calendar.build(&model.calendar, {
            let send = send.clone();
            move |s: &mut S, event, tx: &mut Tx| send(s, Event::Calendar(event), tx)
        });
        let presets = (!self.presets.is_empty()).then(|| {
            let presets = self.presets.iter().enumerate();
            let list = if above {
                row()
                    .w(days)
                    .flex_wrap()
                    .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            } else {
                col().border_sides([0.0, 1.0, 0.0, 0.0], t.border)
            };
            list.gap(SPACE.tight)
                .padding(SPACE.stack)
                .children(presets.map(|(at, preset)| self.preset(at, preset, model, &send)))
        });
        let body = if above { col() } else { row() };
        let body = body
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

    /// The room that the presets need beside the calendar.
    fn presets_width(&self) -> f32 {
        let size = ButtonSize::Sm.metrics(&self.theme);
        let widest = self.presets.iter().map(|preset| {
            let style = text_style(size.font);
            rune::text::measure(&preset.label, &[], style, None).0
        });
        widest.fold(0.0, f32::max) + 2.0 * (size.padding + SPACE.stack) + 1.0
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
            .max_w_frac(1.0)
            .h(size.height)
            .px(size.padding)
            .radius(size.radius)
            .child(
                label(&preset.label, size.font, t.ink)
                    .min_w(0.0)
                    .truncate()
                    .a11y_hidden(),
            );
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
