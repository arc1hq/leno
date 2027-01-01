// SPDX-License-Identifier: MIT-0

//! The fields of a date picker that people can type into.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use gpui::{App, Entity, FocusHandle, Focusable, Subscription, Window, prelude::*};
use leno_gpui::date_field::{self, DateField, Event, Format, Part, Problem};

use super::{
    calendar::{self, Calendar, Date, DateRange, Names, Rules, Status, Value},
    date_popup::OnChange,
    segments::Segments,
};

/// What the last render allows, for a date typed after it.
struct Link {
    rules: Rules<'static>,
    taken: Rc<dyn Fn(Date) -> bool>,
    on_change: OnChange,
}

impl Link {
    fn with<R>(&self, f: impl FnOnce(&Rules<'_>) -> R) -> R {
        f(&Rules {
            unavailable: &*self.taken,
            ..self.rules
        })
    }
}

/// One field, or a start and an end.
pub(crate) struct Typed {
    format: Format,
    calendar: calendar::Model,
    fields: RefCell<Vec<(Entity<DateField>, Subscription)>>,
    /// The value that the fields stand for. They keep a date that is not allowed,
    /// and the app then holds an empty value.
    told: RefCell<Option<Value>>,
    ranged: Cell<bool>,
    link: RefCell<Option<Link>>,
    this: Weak<Self>,
}

impl Typed {
    /// Nothing for a format with a time, which a calendar cannot pick.
    pub fn new(format: Format, calendar: calendar::Model) -> Option<Rc<Self>> {
        let fits = format.has(Part::Day) && !format.has(Part::Hour);
        fits.then(|| {
            Rc::new_cyclic(|this| Self {
                format,
                calendar,
                fields: RefCell::default(),
                told: RefCell::default(),
                ranged: Cell::default(),
                link: RefCell::default(),
                this: this.clone(),
            })
        })
    }

    pub fn focus_handle(&self, cx: &App) -> Option<FocusHandle> {
        let fields = self.fields.borrow();
        fields.first().map(|(field, _)| field.focus_handle(cx))
    }

    /// Show the value of the app again on the next render.
    pub fn forget(&self) {
        self.told.take();
    }

    /// The first date that is typed in full, allowed or not.
    pub fn date(&self, cx: &App) -> Option<Date> {
        self.dates(cx).into_iter().flatten().next()
    }

    fn dates(&self, cx: &App) -> Vec<Option<Date>> {
        let fields = self.fields.borrow();
        let date = |field: &Entity<DateField>| field.read(cx).value()?.date();
        fields.iter().map(|(field, _)| date(field)).collect()
    }

    fn value(&self, cx: &App) -> Value {
        match *self.dates(cx) {
            [Some(start), Some(end)] if start <= end => {
                Value::Range(Some(DateRange::new(start, end)))
            }
            [date] => Value::Single(date),
            _ => Value::Range(None),
        }
    }

    /// Take the value of the app and the rules of this render. Returns the fields.
    pub fn sync(
        &self,
        value: &Value,
        calendar: &Calendar,
        on_change: &OnChange,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Entity<DateField>> {
        self.link.replace(Some(Link {
            rules: calendar.rules,
            taken: calendar.taken(),
            on_change: on_change.clone(),
        }));
        let ranged = matches!(value, Value::Range(_));
        if self.ranged.replace(ranged) != ranged || self.fields.borrow().is_empty() {
            let count = if ranged { 2 } else { 1 };
            let fields = (0..count).map(|_| self.field(window, cx)).collect();
            self.fields.replace(fields);
            self.told.take();
        }
        let fields: Vec<_> = self
            .fields
            .borrow()
            .iter()
            .map(|(f, _)| f.clone())
            .collect();
        if self.told.borrow().as_ref() != Some(value) {
            self.told.replace(Some(value.clone()));
            let dates = value.dates();
            for (at, field) in fields.iter().enumerate() {
                let date = dates.get(at).copied().map(Into::into);
                field.update(cx, |field, cx| field.set(date, window, cx));
            }
        }
        fields
    }

    fn field(&self, window: &mut Window, cx: &mut App) -> (Entity<DateField>, Subscription) {
        let format = self.format.clone();
        let field = cx.new(|cx| DateField::new(format, None, window, cx));
        let this = self.this.clone();
        let heard = window.subscribe(&field, cx, move |field, event: &Event, window, cx| {
            if *event == Event::Change
                && let Some(this) = this.upgrade()
            {
                let date = field.read(cx).value().and_then(date_field::Value::date);
                this.changed(date, window, cx);
            }
        });
        (field, heard)
    }

    fn changed(&self, date: Option<Date>, window: &mut Window, cx: &mut App) {
        if let Some(date) = date {
            self.calendar.reveal(date);
        }
        let typed = self.value(cx);
        let link = self.link.borrow();
        let Some((allowed, on_change)) = link.as_ref().map(|link| {
            let allowed = link.with(|rules| rules.allow(&typed));
            (allowed, link.on_change.clone())
        }) else {
            return;
        };
        drop(link);
        let value = match typed {
            typed if allowed => typed,
            Value::Single(_) => Value::Single(None),
            Value::Range(_) | Value::Multiple(_) => Value::Range(None),
        };
        if self.told.replace(Some(value.clone())).as_ref() != Some(&value) {
            on_change(&value, window, cx);
        }
    }

    /// The rules of the fields, and what is wrong with a range as a whole.
    pub fn segments(&self, names: &'static Names, cx: &App) -> Option<Segments> {
        let link = self.link.borrow();
        let link = link.as_ref()?;
        let mut segments = Segments::new(date_field::Rules {
            names: Some(Rc::new(names.clone())),
            min: link.rules.min.map(Into::into),
            max: link.rules.max.map(Into::into),
            unavailable: Some(link.taken.clone()),
            ..date_field::Rules::new(link.rules.today)
        });
        segments.read_only = link.rules.status != Status::Enabled;
        segments.whole = match *self.dates(cx) {
            [Some(start), Some(end)] if start <= end => {
                let range = Value::Range(Some(DateRange::new(start, end)));
                link.with(|rules| rules.problem(&range)).map(|problem| {
                    let days = match problem {
                        Problem::TooShort => Some(link.rules.min_days),
                        Problem::TooLong => link.rules.max_days,
                        Problem::Partial
                        | Problem::Unreadable
                        | Problem::BeforeMin
                        | Problem::AfterMax
                        | Problem::Unavailable => None,
                    };
                    (
                        problem,
                        days.map_or_else(String::new, |days| days.to_string()),
                    )
                })
            }
            [Some(_), None] | [None, Some(_)] => Some((Problem::Partial, String::new())),
            _ => None,
        };
        Some(segments)
    }
}
