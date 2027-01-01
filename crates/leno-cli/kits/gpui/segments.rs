// SPDX-License-Identifier: MIT-0

//! The parts of a date or a time in a row, and the box around them.

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Div, Entity, Focusable, FontFeatures, SharedString, Stateful, StyleRefinement,
    Window, div, prelude::*, px,
};
use leno_gpui::{
    choices::{self, Status},
    date_field::{self, DateField, Format, Names, Part, Piece, Problem, Rules, Segment},
};

use super::{
    field::Field,
    field_box::{Surface, cross, field_button},
    style::{Theme, restyle, typography},
    theme::SPACE,
};

pub(crate) type Explain = Rc<dyn Fn(Problem, &str) -> SharedString>;

/// What a date field and a time field share.
pub(crate) struct Segments {
    pub rules: Rules,
    pub read_only: bool,
    pub clear: Option<(SharedString, SharedString)>,
    pub trailing: Option<AnyElement>,
    pub explain: Option<Explain>,
    pub ends: [SharedString; 2],
    /// What is wrong with a start and an end together, and the limit it is about.
    pub whole: Option<(Problem, String)>,
    /// Something that hangs from the box is open.
    pub open: bool,
    /// Lay the box out from the right.
    pub rtl: bool,
}

impl Segments {
    pub fn new(rules: Rules) -> Self {
        Self {
            rules,
            read_only: false,
            clear: None,
            trailing: None,
            explain: None,
            ends: ["Start".into(), "End".into()],
            whole: None,
            open: false,
            rtl: false,
        }
    }

    /// Draw one field, or a start and an end.
    pub fn build(
        self,
        theme: &Theme,
        field: Field,
        box_style: &StyleRefinement,
        models: &[Entity<DateField>],
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(field.density.unwrap_or(theme.density));
        let (field, line) = self.line(&t, field, box_style, models, window, cx);
        field.frame(&t, line)
    }

    /// The box, and the field to frame it with. Something can hang from the box.
    pub fn line(
        mut self,
        t: &Theme,
        mut field: Field,
        box_style: &StyleRefinement,
        models: &[Entity<DateField>],
        window: &mut Window,
        cx: &mut App,
    ) -> (Field, Stateful<Div>) {
        self.configure(field.disabled, models, window, cx);
        if field.error.is_empty()
            && let Some(error) = self.error(models, window, cx)
        {
            field.error = error;
        }
        let Self {
            read_only,
            clear,
            trailing,
            ends,
            open,
            rtl,
            ..
        } = self;
        let key = field.key.clone();
        let surface = Surface {
            focused: open || models.iter().any(|model| model.read(cx).is_focused(window)),
            invalid: !field.error.is_empty(),
            disabled: field.disabled,
        };
        let group = match models {
            [model] => Some(row(t, &key, model, window, cx)),
            _ => None,
        };
        let group = group.unwrap_or_else(|| {
            let mut group = div().id(key.clone()).flex().items_center();
            for (at, (model, name)) in models.iter().zip(ends).enumerate() {
                let key = format!("{key}-{}", if at == 0 { "start" } else { "end" });
                let part = row(t, &key, model, window, cx).aria_label(name);
                let part = DateField::control(model, part, false, "", "", cx);
                if at > 0 {
                    let dash = div().px(px(SPACE.inline)).text_color(t.muted);
                    group = group.child(dash.child("\u{2013}"));
                }
                group = group.child(part);
            }
            group
        });
        let first = models.first();
        let group = group
            .debug_selector(|| key.to_string())
            .aria_label(field.name.clone());
        let group = match first {
            Some(model) => DateField::control(
                model,
                group,
                field.required,
                &field.error,
                &field.description,
                cx,
            ),
            None => group,
        };
        let control = t.control();
        let area = div()
            .id(format!("{key}-area"))
            .flex()
            .flex_1()
            .items_center()
            .h_full()
            .min_w(px(0.))
            .whitespace_nowrap()
            // The first part has room of its own around its text.
            .map(|el| {
                let edge = px(control.padding - SPACE.tight);
                if rtl { el.pr(edge) } else { el.pl(edge) }
            })
            .child(group.when(rtl, Styled::ml_auto));
        let tabular = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let line = surface
            .build(&t, box_style)
            .id(format!("{key}-field"))
            .debug_selector(|| format!("{key}-field"))
            .h(px(control.height))
            .w_full()
            .map(|el| {
                let edge = px(SPACE.tight);
                if rtl {
                    el.flex_row_reverse().pl(edge)
                } else {
                    el.pr(edge)
                }
            })
            .font_features(tabular)
            .child(typography(
                DateField::beside(models, area, window, cx),
                t.sizes().field,
            ));
        let empty = models.iter().all(|model| model.read(cx).is_empty());
        let clear = clear.filter(|_| !read_only && !field.disabled && !empty);
        let line = line
            .children(clear.map(|(key, name)| clear_button(t, models, key, name)))
            .children(trailing);
        let line = restyle(line, box_style);
        let field = match first {
            Some(model) => field.focus(model.focus_handle(cx)),
            None => field,
        };
        (field, line)
    }

    fn configure(
        &mut self,
        disabled: bool,
        models: &[Entity<DateField>],
        window: &mut Window,
        cx: &mut App,
    ) {
        self.rules.status = if disabled {
            Status::Disabled
        } else if self.read_only {
            Status::ReadOnly
        } else {
            Status::Enabled
        };
        let mut rules = self.rules.clone();
        for model in models {
            DateField::configure(model, rules.clone(), window, cx);
            rules = rules.starting(model.read(cx).value());
        }
        if let [start, end] = models {
            DateField::pair(start, end, cx);
        }
    }

    /// What is wrong with the value, once it is time to say so.
    fn error(
        &self,
        models: &[Entity<DateField>],
        window: &Window,
        cx: &App,
    ) -> Option<SharedString> {
        let mut rules = self.rules.clone();
        for model in models {
            let model = model.read(cx);
            if let Some(problem) = model.problem() {
                let limit = rules.limit(problem, model.format()).unwrap_or_default();
                return Some(match &self.explain {
                    Some(explain) => explain(problem, &limit),
                    None => explained(problem, &limit, model.format()).into(),
                });
            }
            // The start that an end is measured against may still change.
            if model.is_focused(window) {
                return None;
            }
            rules = rules.starting(model.value());
        }
        let (problem, limit) = self.whole.as_ref()?;
        Some(match &self.explain {
            Some(explain) => explain(*problem, limit),
            None => explained_whole(*problem, limit).into(),
        })
    }
}

/// The words for a start and an end that are right on their own.
fn explained_whole(problem: Problem, limit: &str) -> String {
    let days = if limit == "1" { "day" } else { "days" };
    match problem {
        Problem::TooShort => format!("Choose at least {limit} {days}."),
        Problem::TooLong => format!("Choose at most {limit} {days}."),
        Problem::Partial => "Enter both dates.".to_owned(),
        Problem::Unavailable | Problem::Unreadable | Problem::BeforeMin | Problem::AfterMax => {
            "Some of these dates are not available.".to_owned()
        }
    }
}

fn explained(problem: Problem, limit: &str, format: &Format) -> String {
    match problem {
        Problem::Partial | Problem::Unreadable => {
            let what = match (format.has(Part::Day), format.has(Part::Hour)) {
                (true, true) => "date and time",
                (true, false) => "date",
                (false, _) => "time",
            };
            if problem == Problem::Partial {
                format!("Enter a full {what}.")
            } else {
                format!("The pasted text is not a {what}.")
            }
        }
        Problem::BeforeMin => format!("Enter {limit} or later."),
        Problem::AfterMax => format!("Enter {limit} or earlier."),
        Problem::Unavailable => "This date is not available.".to_owned(),
        Problem::TooShort | Problem::TooLong => explained_whole(problem, limit),
    }
}

/// The parts of one field and the text between them.
fn row(
    theme: &Theme,
    key: &str,
    model: &Entity<DateField>,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let this = model.read(cx);
    let pieces = this.pieces(window).into_iter().map(|piece| match piece {
        Piece::Text(text) => div().text_color(theme.muted).child(text).into_any_element(),
        Piece::Segment(segment) => {
            let face = face(theme, key, &segment, this.names());
            DateField::segment(model, &segment, face, cx).into_any_element()
        }
    });
    let rtl = this.format().is_rtl();
    div()
        .id(SharedString::from(key.to_owned()))
        .flex()
        .when(rtl, Styled::flex_row_reverse)
        .items_center()
        .children(pieces)
}

fn face(theme: &Theme, key: &str, segment: &Segment, names: &Names) -> Stateful<Div> {
    let id = date_field::key(key, segment.part);
    let room = segment.widest(names).into_iter();
    // Nobody sees these. They keep the width while digits come and go.
    let room = room.map(|text| div().h(px(0.)).overflow_hidden().child(text));
    div()
        .debug_selector(|| id.clone())
        .id(SharedString::from(id))
        .flex()
        .flex_none()
        .flex_col()
        .items_center()
        .px(px(SPACE.tight))
        .rounded(px(theme.radii.sm))
        .text_color(if segment.empty {
            theme.muted
        } else {
            theme.ink
        })
        .when(segment.active, |el| el.bg(theme.accent.alpha(0.18)))
        .child(segment.text.clone())
        .children(room)
}

fn clear_button(
    theme: &Theme,
    models: &[Entity<DateField>],
    key: SharedString,
    name: SharedString,
) -> Stateful<Div> {
    let icon = cross(theme.ink, theme.control().icon);
    let models = models.to_vec();
    let face = field_button(theme, key, name).child(icon);
    choices::button(face, Status::Enabled, move |_, window, cx| {
        for model in &models {
            model.update(cx, |model, cx| model.clear(window, cx));
        }
        if let Some(first) = models.first() {
            first.focus_handle(cx).focus(window, cx);
        }
    })
}

/// Builder options that a date field and a time field pass to their [`Segments`].
macro_rules! segment_options {
    () => {
        /// Show the value and let people copy it, but not change it.
        pub fn read_only(mut self, read_only: bool) -> Self {
            self.line.read_only = read_only;
            self
        }

        /// The words of another language: placeholders, months, AM and PM, and the
        /// names of the parts.
        pub fn names(mut self, names: std::rc::Rc<leno_gpui::date_field::Names>) -> Self {
            self.line.rules.names = Some(names);
            self
        }

        /// The names of a start and an end, for assistive technology.
        pub fn ends(
            mut self,
            start: impl Into<gpui::SharedString>,
            end: impl Into<gpui::SharedString>,
        ) -> Self {
            self.line.ends = [start.into(), end.into()];
            self
        }

        /// Provide a stable key and accessible name for the clear button.
        pub fn clear(
            mut self,
            key: impl Into<gpui::SharedString>,
            name: impl Into<gpui::SharedString>,
        ) -> Self {
            self.line.clear = Some((key.into(), name.into()));
            self
        }

        /// Put a button at the end of the field.
        pub fn trailing(mut self, element: impl gpui::IntoElement) -> Self {
            self.line.trailing = Some(element.into_any_element());
            self
        }

        /// Word the errors for values that are unfinished or past a limit. The
        /// text is that of the limit. An [`error`](Self::error) of your own
        /// comes first.
        pub fn explain<T: Into<gpui::SharedString>>(
            mut self,
            explain: impl Fn(leno_gpui::date_field::Problem, &str) -> T + 'static,
        ) -> Self {
            self.line.explain = Some(std::rc::Rc::new(move |problem, limit| {
                explain(problem, limit).into()
            }));
            self
        }

        /// Subscribe to [`Event`] on the model for changes, focus and Return.
        pub fn build(
            self,
            theme: super::style::Theme,
            model: &gpui::Entity<Model>,
            window: &mut gpui::Window,
            cx: &mut gpui::App,
        ) -> gpui::Div {
            let models = std::slice::from_ref(model);
            self.line
                .build(&theme, self.field, &self.box_style, models, window, cx)
        }

        /// A start and an end that read as one control. Typing and the arrow keys
        /// go from one to the other.
        pub fn build_range(
            self,
            theme: super::style::Theme,
            start: &gpui::Entity<Model>,
            end: &gpui::Entity<Model>,
            window: &mut gpui::Window,
            cx: &mut gpui::App,
        ) -> gpui::Div {
            let models = [start.clone(), end.clone()];
            self.line
                .build(&theme, self.field, &self.box_style, &models, window, cx)
        }
    };
}
pub(crate) use segment_options;
