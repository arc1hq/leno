// SPDX-License-Identifier: MIT-0

//! A field that opens a calendar, for one date or for a range. Keep a [`Model`] in the
//! app. With [`Model::typed`] people can also type.

use super::date_popup::{Adjust, DatePopup};
use super::field::{Field, field_options};
use super::field_box::{affix, field_surface};
use super::icons;
use super::segments::Explain;
use super::style::{Part as Style, Theme, label, restyle};
use super::theme::SPACE;
use leno_rune::button::{self, Status as Press};
use rune::{El, Key, KeyEvent, Tx, col, icon, row};

pub use super::calendar::{
    Calendar, Date, DateRange, ENGLISH, Month, Names, Options, Rules, Status, Turn, Value, Weekday,
    Weeks,
};
pub use super::date_popup::{Event, Model, Preset};
pub use super::segments::End;
pub use leno_rune::date_field::{Format, Problem};

/// It closes once a date or both ends of a range are picked. With several dates it
/// stays open. Escape leaves the value alone. With a read-only [`Rules::status`]
/// people can open it and look around, but not pick.
#[must_use]
pub struct DatePicker<'a> {
    theme: Theme,
    field: Field<'a>,
    options: &'a Options<'a>,
    placeholder: Option<String>,
    clear: Option<String>,
    presets: Vec<Preset>,
    calendar: Option<Adjust<'a>>,
    ends: Option<[String; 2]>,
    explain: Option<Explain<'a>>,
    box_style: Option<Style<'a>>,
}

impl<'a> DatePicker<'a> {
    /// Pass the same options to [`Model::on`]. The label and message derive their keys
    /// from the id as in [`Field::new`]. The other parts use `{id}-box`, `{id}-clear`,
    /// `{id}-popup` and `{id}-calendar`. Fields to type into use the keys of a date
    /// input, and `{id}-open` for the button that opens the calendar.
    pub fn new(theme: Theme, name: impl Into<String>, options: &'a Options<'a>) -> Self {
        Self {
            theme,
            field: Field::new(options.id, name),
            options,
            placeholder: None,
            clear: None,
            presets: Vec::new(),
            calendar: None,
            ends: None,
            explain: None,
            box_style: None,
        }
    }

    field_options!();

    /// Shown while nothing is picked. A field that people type into shows the order of
    /// its parts instead, and names the button for the calendar with this text.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// Show a button with this accessible name that empties the field.
    pub fn clear(mut self, name: impl Into<String>) -> Self {
        self.clear = Some(name.into());
        self
    }

    /// Dates or ranges to pick at once, beside the calendar. One that the rules do not
    /// allow is dim and does nothing.
    pub fn presets(mut self, presets: impl IntoIterator<Item = Preset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// Set the options of the calendar inside, such as week numbers.
    pub fn calendar(mut self, adjust: Adjust<'a>) -> Self {
        self.calendar = Some(adjust);
        self
    }

    /// The names of the start and the end that people type, for assistive technology.
    pub fn ends(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
        self.ends = Some([start.into(), end.into()]);
        self
    }

    /// Word the errors for typed dates that are unfinished or not allowed. The text is
    /// that of the limit. An [`error`](Self::error) of your own comes first.
    pub fn explain<T: Into<String>>(mut self, explain: impl Fn(Problem, &str) -> T + 'a) -> Self {
        self.explain = Some(Box::new(move |problem, limit| {
            explain(problem, limit).into()
        }));
        self
    }

    /// Restyle the box of the field.
    pub fn style_box(mut self, style: Style<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Mount inside an overlay root. `bind` must return the same model as `model`. Pass
    /// every event to [`Model::on`] with the same options. Close the model when
    /// disabling the field.
    pub fn build<S: 'static>(
        mut self,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = self.field.resolve(&self.theme);
        if self.options.rules.status == Status::Disabled {
            self.field.disabled = true;
        }
        if model.typed.used {
            return self.typed(&t, model, bind, send);
        }
        let disabled = self.field.disabled;
        let id = self.options.id;
        let invalid = self.field.invalid();
        let mut line = field_surface(
            &t,
            row().center_y().w_full().h(t.control().height),
            model.is_open(),
            invalid,
            disabled,
        )
        .key(format!("{id}-box"))
        .child(self.trigger(&t, model, &bind, &send));
        let clears = self.options.rules.status == Status::Enabled && !model.value().is_empty();
        if let Some(name) = self.clear.as_ref().filter(|_| clears && !disabled) {
            let key = format!("{id}-clear");
            let send = send.clone();
            let clear = button::bind(
                affix(&t, &key, name, &icons::X),
                Press::Enabled,
                move |s: &mut S, tx| send(s, Event::Clear, tx),
            );
            line = line
                .pr(SPACE.tight)
                .focus_within_ring_except(&key)
                .child(clear);
        }
        let popup = DatePopup {
            theme: t,
            name: self.field.name(),
            options: self.options,
            presets: &self.presets,
            adjust: self.calendar,
        };
        let popup = if disabled {
            None
        } else {
            popup.build(model, bind, send)
        };
        let root = col()
            .w_full()
            .child(restyle(line, self.box_style))
            .children(popup);
        self.field.stack(&t, root)
    }

    /// The fields to type into, and the button that opens the calendar.
    fn typed<S: 'static>(
        self,
        t: &Theme,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let typed = &model.typed;
        let id = self.options.id;
        let disabled = self.field.disabled;
        let name = format!("{}, {}", self.field.name(), self.hint(model.value()));
        let button = affix(t, &format!("{id}-open"), &name, &icons::CALENDAR_BLANK);
        let mut segments = typed.segments(self.options);
        segments.trailing = Some(self.opener(button, model, &bind, &send));
        segments.clear = self.clear.map(|name| (format!("{id}-clear"), name));
        segments.explain = self.explain;
        segments.open = model.is_open();
        if let Some(ends) = self.ends {
            segments.ends = ends;
        }
        let popup = DatePopup {
            theme: *t,
            name: self.field.name(),
            options: self.options,
            presets: &self.presets,
            adjust: self.calendar,
        };
        let popup = if disabled {
            None
        } else {
            popup.build(model, bind.clone(), send.clone())
        };
        let opens = send.clone();
        segments.wrap = Some(Box::new(move |line: El| {
            let line = line.on_key_preview(move |s: &mut S, event: &KeyEvent, tx| {
                let mods = event.mods;
                let plain = !(mods.ctrl || mods.cmd || mods.logo || mods.shift);
                let opening = event.key == Key::Down && mods.alt && plain;
                if opening {
                    opens(s, Event::Open, tx);
                }
                opening
            });
            col().w_full().child(line).children(popup)
        }));
        if typed.ranged {
            let models = [&typed.start, &typed.end];
            segments.range(
                t,
                self.field,
                self.box_style,
                models,
                move |s: &mut S, end| bind(s).typed.field(end),
                move |s: &mut S, end, event, tx| send(s, Event::Typed(end, event), tx),
            )
        } else {
            segments.single(
                t,
                self.field,
                self.box_style,
                &typed.start,
                move |s: &mut S| bind(s).typed.field(End::Start),
                move |s: &mut S, event, tx| send(s, Event::Typed(End::Start, event), tx),
            )
        }
    }

    fn hint(&self, value: &Value) -> String {
        let hint = match value {
            Value::Single(_) => "Pick a date",
            Value::Multiple(_) => "Pick dates",
            Value::Range(_) => "Pick a range",
        };
        self.placeholder.clone().unwrap_or_else(|| hint.to_owned())
    }

    /// Bind a button that opens the calendar.
    fn opener<S: 'static>(
        &self,
        face: El,
        model: &Model,
        bind: &(impl Fn(&mut S) -> &mut Model + Clone + 'static),
        send: &(impl Fn(&mut S, Event, &mut Tx) + Clone + 'static),
    ) -> El {
        let (bind, send) = (bind.clone(), send.clone());
        model
            .popup
            .trigger(face, move |s: &mut S| &mut bind(s).popup)
            .chain_on_press(move |s: &mut S, tx: &mut Tx| send(s, Event::Trigger, tx))
            .disabled(self.field.disabled)
    }

    fn trigger<S: 'static>(
        &self,
        t: &Theme,
        model: &Model,
        bind: &(impl Fn(&mut S) -> &mut Model + Clone + 'static),
        send: &(impl Fn(&mut S, Event, &mut Tx) + Clone + 'static),
    ) -> El {
        let control = t.control();
        let chosen = text(model.value(), self.options.names);
        let ink = if chosen.is_some() { t.ink } else { t.muted };
        let text = chosen.unwrap_or_else(|| self.hint(model.value()));
        let face = row()
            .center_y()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .gap(SPACE.stack)
            .px(control.padding)
            .no_focus_ring()
            .label(format!("{}, {text}", self.field.name()))
            .child(
                icon(&icons::CALENDAR_BLANK, control.icon)
                    .color(t.muted)
                    .a11y_hidden(),
            )
            .child(
                label(text, t.sizes().field, ink)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .a11y_hidden(),
            );
        let read_only = self.options.rules.status == Status::ReadOnly;
        let face = self.field.describe(face).read_only(read_only);
        self.opener(face, model, bind, send)
    }
}

fn text(value: &Value, names: &Names) -> Option<String> {
    Some(match value {
        Value::Single(date) => names.medium((*date)?),
        Value::Range(range) => names.range((*range)?),
        Value::Multiple(dates) if dates.is_empty() => return None,
        Value::Multiple(dates) => {
            let dates: Vec<_> = dates.iter().map(|date| names.medium(*date)).collect();
            dates.join("; ")
        }
    })
}
