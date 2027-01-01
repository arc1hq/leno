// SPDX-License-Identifier: MIT-0

//! A field that opens a calendar, for one date or for a range. Keep a [`Model`] in
//! the view and the [`Value`] beside it. With [`Model::typed`] people can also type.

use std::rc::Rc;

use gpui::{App, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px};
pub use leno_gpui::date_field::{Format, Problem};
use leno_gpui::{choices, input::describe};

pub use super::calendar::{
    Calendar, Date, DateRange, ENGLISH, Month, Names, Rules, Status, Turn, Value, Weekday, Weeks,
};
pub use super::date_popup::{Model, Preset};
use super::{
    date_popup::{DatePopup, OnChange},
    date_typed::Typed,
    field::{Field, field_options},
    field_box::{Surface, field_button},
    icons::{CALENDAR_BLANK, X},
    segments::Explain,
    style::{Theme, restyle, typography},
    theme::SPACE,
};

type Adjust = Box<dyn FnOnce(Calendar) -> Calendar>;

/// It closes once a date or both ends of a range are picked. With several dates it
/// stays open. Escape leaves the value alone. With a read-only [`Rules::status`]
/// people can open it and look around, but not pick.
#[must_use]
pub struct DatePicker {
    theme: Theme,
    field: Field,
    box_style: StyleRefinement,
    rules: Rules<'static>,
    names: &'static Names,
    hint: Option<SharedString>,
    clear: Option<SharedString>,
    presets: Vec<Preset>,
    calendar: Option<Adjust>,
    ends: Option<[SharedString; 2]>,
    explain: Option<Explain>,
    rtl: bool,
}

impl DatePicker {
    pub fn new(
        theme: Theme,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        rules: Rules<'static>,
    ) -> Self {
        Self {
            theme,
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            rules,
            names: &ENGLISH,
            hint: None,
            clear: None,
            presets: Vec::new(),
            calendar: None,
            ends: None,
            explain: None,
            rtl: false,
        }
    }

    field_options!();

    /// Shown while nothing is picked. A field that people type into shows the order
    /// of its parts instead, and names the button for the calendar with this text.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = Some(text.into());
        self
    }

    /// Show a button with this accessible name that empties the field.
    pub fn clear(mut self, name: impl Into<SharedString>) -> Self {
        self.clear = Some(name.into());
        self
    }

    /// Dates or ranges to pick at once, beside the calendar. One that the rules do
    /// not allow is dim and does nothing.
    pub fn presets(mut self, presets: impl IntoIterator<Item = Preset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// Set the options of the calendar inside, such as week numbers.
    pub fn calendar(mut self, adjust: impl FnOnce(Calendar) -> Calendar + 'static) -> Self {
        self.calendar = Some(Box::new(adjust));
        self
    }

    /// The names of the start and the end that people type, for assistive technology.
    pub fn ends(mut self, start: impl Into<SharedString>, end: impl Into<SharedString>) -> Self {
        self.ends = Some([start.into(), end.into()]);
        self
    }

    /// Word the errors for typed dates that are unfinished or not allowed. The text is
    /// that of the limit. An [`error`](Self::error) of your own comes first.
    pub fn explain<T: Into<SharedString>>(
        mut self,
        explain: impl Fn(Problem, &str) -> T + 'static,
    ) -> Self {
        self.explain = Some(Rc::new(move |problem, limit| {
            explain(problem, limit).into()
        }));
        self
    }

    /// The words of another language, for the field and its calendar.
    pub fn names(mut self, names: &'static Names) -> Self {
        self.names = names;
        self
    }

    /// Lay the field and the calendar out from the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// `on_change` gets each value that people pick. The field shows the one it gets
    /// on the next render, so the app may refuse.
    pub fn build(
        mut self,
        model: &Model,
        value: &Value,
        on_change: impl Fn(&Value, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = self
            .theme
            .with_density(self.field.density.unwrap_or(self.theme.density));
        let disabled = self.field.disabled || self.rules.status == Status::Disabled;
        if disabled {
            self.rules.status = Status::Disabled;
        }
        self.field.disabled = disabled;
        if disabled && model.is_open() {
            // A popup cannot close while it is drawn.
            let model = model.clone();
            window.defer(cx, move |window, cx| model.close(window, cx));
        }
        let on_change: OnChange = Rc::new(on_change);
        let calendar = Calendar::new(
            t,
            format!("{}-calendar", self.field.key),
            self.field.name.clone(),
            self.rules,
        )
        .names(self.names)
        .rtl(self.rtl);
        let calendar = match self.calendar.take() {
            Some(adjust) => adjust(calendar),
            None => calendar,
        };
        let popup = DatePopup {
            theme: t,
            name: self.field.name.clone(),
            calendar,
            presets: std::mem::take(&mut self.presets),
            rtl: self.rtl,
        };
        let typed = model.typed.clone();
        if let Some(typed) = typed.filter(|_| !matches!(value, Value::Multiple(_))) {
            return self.typed(&t, &typed, popup, model, value, on_change, window, cx);
        }
        let line = self.line(&t, model, value, &on_change, window);
        let control = popup.attach(line, model, value, on_change, window, cx);
        let focus = model.popup.trigger_focus().clone();
        self.field.focus(focus).frame(&t, control)
    }

    /// The fields to type into, and the button that opens the calendar.
    #[expect(clippy::too_many_arguments, reason = "the parts of one render")]
    fn typed(
        mut self,
        t: &Theme,
        typed: &Typed,
        popup: DatePopup,
        model: &Model,
        value: &Value,
        on_change: OnChange,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let fields = typed.sync(value, &popup.calendar, &on_change, window, cx);
        let Some(mut segments) = typed.segments(self.names, cx) else {
            return div();
        };
        let key = &self.field.key;
        let name = format!("{}, {}", self.field.name, self.hint(value));
        let button = field_button(t, format!("{key}-open"), name)
            .child(CALENDAR_BLANK.draw(t.control().icon, t.ink));
        let button = model.popup.trigger(button, self.field.disabled);
        segments.trailing = Some(button.into_any_element());
        segments.clear = self
            .clear
            .take()
            .map(|name| (format!("{key}-clear").into(), name));
        segments.explain = self.explain.take();
        segments.open = model.is_open();
        segments.rtl = self.rtl;
        if let Some(ends) = self.ends.take() {
            segments.ends = ends;
        }
        let (field, line) = segments.line(t, self.field, &self.box_style, &fields, window, cx);
        let opens = model.clone();
        let control = popup
            .attach(line, model, value, on_change, window, cx)
            .on_key_down(move |event, window, cx| {
                let stroke = &event.keystroke;
                let alt = gpui::Modifiers::alt();
                if stroke.key == "down" && stroke.modifiers == alt && !opens.is_open() {
                    opens.open(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
        field.frame(t, control)
    }

    fn hint(&self, value: &Value) -> SharedString {
        let hint = match value {
            Value::Single(_) => "Pick a date",
            Value::Multiple(_) => "Pick dates",
            Value::Range(_) => "Pick a range",
        };
        self.hint.clone().unwrap_or_else(|| hint.into())
    }

    /// The box with the button that opens the calendar, and the one that clears.
    fn line(
        &self,
        t: &Theme,
        model: &Model,
        value: &Value,
        on_change: &OnChange,
        window: &Window,
    ) -> Div {
        let key = &self.field.key;
        let surface = Surface {
            focused: model.is_open() || model.popup.trigger_focus().is_focused(window),
            invalid: !self.field.error.is_empty(),
            disabled: self.field.disabled,
        };
        let clear = self.clear.clone();
        let clear = clear.filter(|_| self.rules.status == Status::Enabled && !value.is_empty());
        let clear = clear.map(|name| {
            let face = field_button(t, format!("{key}-clear"), name);
            let empty = match value {
                Value::Single(_) => Value::Single(None),
                Value::Multiple(_) => Value::Multiple(Vec::new()),
                Value::Range(_) => Value::Range(None),
            };
            let (on_change, focus) = (on_change.clone(), model.popup.trigger_focus().clone());
            let face = face.child(X.draw(t.control().icon, t.ink));
            choices::button(face, Status::Enabled, move |_, window, cx| {
                // The button goes away with the value.
                focus.focus(window, cx);
                on_change(&empty, window, cx);
            })
        });
        let line = surface
            .build(t, &self.box_style)
            .debug_selector(|| format!("{key}-field"))
            .w_full()
            .h(px(t.control().height))
            .when(self.rtl, Styled::flex_row_reverse)
            .child(self.trigger(t, model, value))
            .when_some(clear, |el, clear| {
                let el = el.child(clear);
                if self.rtl {
                    el.pl(px(SPACE.tight))
                } else {
                    el.pr(px(SPACE.tight))
                }
            });
        restyle(typography(line, t.sizes().field), &self.box_style)
    }

    fn trigger(&self, t: &Theme, model: &Model, value: &Value) -> Stateful<Div> {
        let Field {
            key,
            name,
            description,
            error,
            required,
            ..
        } = &self.field;
        let control = t.control();
        let chosen = text(value, self.names);
        let ink = if chosen.is_some() { t.ink } else { t.muted };
        let text = chosen.unwrap_or_else(|| self.hint(value));
        let state = match self.rules.status {
            Status::Disabled => "Disabled",
            Status::ReadOnly => "Read only",
            Status::Enabled | Status::Unavailable | Status::Busy => "",
        };
        let about = describe(state, *required, error, description);
        let face = div()
            .id(key.clone())
            .debug_selector(|| key.to_string())
            .aria_label(format!("{name}, {text}"))
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .when(self.rtl, Styled::flex_row_reverse)
            .gap(px(SPACE.stack))
            .px(px(control.padding))
            .cursor_default()
            .text_color(ink)
            .child(CALENDAR_BLANK.draw(control.icon, t.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(self.rtl, Styled::text_right)
                    .child(text),
            );
        model
            .popup
            .trigger(face, self.field.disabled)
            .when(!about.is_empty(), |el| el.aria_description(about))
    }
}

fn text(value: &Value, names: &Names) -> Option<SharedString> {
    let text = match value {
        Value::Single(date) => names.medium((*date)?),
        Value::Range(range) => names.range((*range)?),
        Value::Multiple(dates) => {
            let dates: Vec<_> = dates.iter().map(|date| names.medium(*date)).collect();
            if dates.is_empty() {
                return None;
            }
            dates.join("; ")
        }
    };
    Some(text.into())
}
