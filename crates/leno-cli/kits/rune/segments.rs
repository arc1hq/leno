// SPDX-License-Identifier: MIT-0

//! The parts of a date or a time in a row, and the box around them.

use super::field::Field;
use super::field_box::{affix, field_surface};
use super::icons;
use super::style::{Part as Style, Theme, label, restyle, text_style};
use super::theme::SPACE;
use leno_rune::button::Status;
use leno_rune::date_field::{
    DateField, Event, Format, Model, Names, Part, Piece, Problem, Rules, Segment,
};
use leno_rune::label::Label;
use rune::{Color, Direction, El, Tx, col, row};

/// One field of a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

pub(crate) type Explain<'a> = Box<dyn Fn(Problem, &str) -> String + 'a>;
type Wrap<'a> = Box<dyn FnOnce(El) -> El + 'a>;

/// What a date field and a time field share.
pub(crate) struct Segments<'a> {
    pub rules: Rules,
    pub read_only: bool,
    pub clear: Option<(String, String)>,
    pub trailing: Option<El>,
    pub explain: Option<Explain<'a>>,
    pub ends: [String; 2],
    /// What is wrong with a start and an end together, and the limit it is about.
    pub whole: Option<(Problem, String)>,
    /// Something that hangs from the box is open.
    pub open: bool,
    /// Put the box with what hangs from it.
    pub wrap: Option<Wrap<'a>>,
}

impl<'a> Segments<'a> {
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
            wrap: None,
        }
    }

    pub fn single<S: 'static>(
        mut self,
        theme: &Theme,
        field: Field<'a>,
        box_style: Option<Style<'a>>,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + 'static,
    ) -> El {
        let theme = field.resolve(theme);
        self.rules.status = self.status(field.disabled);
        let field = self.report(field, &[model]);
        let bound = DateField::new(field.key.as_str(), self.rules.clone(), get, send);
        let group = bound.control(line(&theme, &bound, model, self.rules.words()));
        self.frame(&theme, &field, box_style, group, &[&bound], &[model])
    }

    pub fn range<S: 'static>(
        mut self,
        theme: &Theme,
        field: Field<'a>,
        box_style: Option<Style<'a>>,
        models: [&Model; 2],
        get: impl Fn(&mut S, End) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, End, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = field.resolve(theme);
        self.rules.status = self.status(field.disabled);
        let field = self.report(field, &models);
        let [start, end] = models;
        let bind = |end, rules: Rules| {
            let (get, send) = (get.clone(), send.clone());
            let name = match end {
                End::Start => "start",
                End::End => "end",
            };
            DateField::new(
                format!("{}-{name}", field.key),
                rules,
                move |s: &mut S| get(s, end),
                move |s: &mut S, event, tx: &mut Tx| send(s, end, event, tx),
            )
        };
        let mut first = bind(End::Start, self.rules.clone());
        let mut last = bind(End::End, self.rules.clone().starting(start.value()));
        DateField::pair(&mut first, &mut last);
        let names = self.rules.words();
        let [start_name, end_name] = &self.ends;
        let dash = label("\u{2013}", theme.sizes().field, theme.muted);
        let rtl = start.format().is_rtl();
        let group = directed(row(), rtl)
            .center_y()
            .role("group")
            .child(
                first
                    .control(line(&theme, &first, start, names))
                    .label(start_name.as_str()),
            )
            .child(dash.px(SPACE.inline).a11y_hidden())
            .child(
                last.control(line(&theme, &last, end, names))
                    .label(end_name.as_str()),
            );
        self.frame(&theme, &field, box_style, group, &[&first, &last], &models)
    }

    fn status(&self, disabled: bool) -> Status {
        if disabled {
            Status::Disabled
        } else if self.read_only {
            Status::ReadOnly
        } else {
            Status::Enabled
        }
    }

    /// Say what is wrong with the value, unless the app has an error of its own.
    fn report(&self, field: Field<'a>, models: &[&Model]) -> Field<'a> {
        if field.invalid() {
            return field;
        }
        let mut rules = self.rules.clone();
        for model in models {
            if let Some(problem) = model.problem(&rules) {
                let limit = rules.limit(problem, model.format()).unwrap_or_default();
                return field.error(match &self.explain {
                    Some(explain) => explain(problem, &limit),
                    None => explained(problem, &limit, model.format()),
                });
            }
            // The start that an end is measured against may still change.
            if model.is_focused() {
                return field;
            }
            rules = rules.starting(model.value());
        }
        match &self.whole {
            Some((problem, limit)) => field.error(match &self.explain {
                Some(explain) => explain(*problem, limit),
                None => explained_whole(*problem, limit),
            }),
            None => field,
        }
    }

    fn frame<S: 'static>(
        self,
        theme: &Theme,
        field: &Field<'a>,
        box_style: Option<Style<'a>>,
        group: El,
        fields: &[&DateField<S>],
        models: &[&Model],
    ) -> El {
        let control = theme.control();
        let (key, target) = field.label();
        let group = Label { key: &key, target }.control(field.describe(group));
        let area = row()
            .center_y()
            .h_full()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            // The first part has room of its own around its text.
            .pl(control.padding - SPACE.tight)
            // It fills the area, so that the parts start from the right in a mirrored one.
            .child(row().grow(1.0).center_y().child(group));
        let focused = self.open || models.iter().any(|model| model.is_focused());
        let after = format!("{}-after", field.key);
        let surface = field_surface(
            theme,
            row().center_y().h(control.height).w_full().pr(SPACE.tight),
            focused,
            field.invalid(),
            field.disabled,
        );
        let usable = !field.disabled && !self.read_only;
        let filled = models.iter().any(|model| !model.is_empty());
        let clear = self
            .clear
            .filter(|_| usable && filled)
            .map(|(key, name)| DateField::clear(fields, affix(theme, &key, &name, &icons::X)));
        let surface = surface
            .key(format!("{}-field", field.key))
            .focus_within_ring_except(after.clone())
            .child(DateField::beside(fields, models, area));
        let buttons = clear.into_iter().chain(self.trailing);
        let mut buttons = buttons.peekable();
        let surface = if buttons.peek().is_some() {
            surface.child(row().key(after).center_y().children(buttons))
        } else {
            surface
        };
        let surface = restyle(surface, box_style);
        let surface = match self.wrap {
            Some(wrap) => wrap(surface),
            None => surface,
        };
        field.stack(theme, surface)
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

fn directed(line: El, rtl: bool) -> El {
    line.dir(if rtl { Direction::Rtl } else { Direction::Ltr })
}

/// The parts of one field and the text between them.
fn line<S: 'static>(theme: &Theme, field: &DateField<S>, model: &Model, names: &Names) -> El {
    let font = theme.sizes().field;
    let pieces = model.pieces(names).into_iter().map(|piece| match piece {
        Piece::Text(text) => label(text, font, theme.muted).a11y_hidden(),
        Piece::Segment(segment) => {
            let face = face(theme, &segment, names);
            field.segment(model, &segment, text_style(font), face)
        }
    });
    directed(row(), model.format().is_rtl())
        .center_y()
        .children(pieces)
}

fn face(theme: &Theme, segment: &Segment, names: &Names) -> El {
    let font = theme.sizes().field;
    let text = |text: &str, color| {
        let style = text_style(font).features("'tnum' 1");
        rune::text(text).font(style).color(color)
    };
    let ink = if segment.empty {
        theme.muted
    } else {
        theme.ink
    };
    let room = segment.widest(names).into_iter();
    // Nobody sees these. They keep the width while digits come and go.
    let room = room.map(|room| text(&room, Color::TRANSPARENT).h(0.0));
    let face = col()
        .center()
        .px(SPACE.tight)
        .radius(theme.radii.sm)
        .child(text(&segment.text, ink))
        .children(room);
    if segment.active {
        face.fill(theme.accent.alpha(0.18))
    } else {
        face
    }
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
        pub fn names(mut self, names: std::rc::Rc<leno_rune::date_field::Names>) -> Self {
            self.line.rules.names = Some(names);
            self
        }

        /// The names of a start and an end, for assistive technology.
        pub fn ends(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
            self.line.ends = [start.into(), end.into()];
            self
        }

        /// Give the clear button its own stable key and accessible name.
        pub fn clear(mut self, key: impl Into<String>, name: impl Into<String>) -> Self {
            self.line.clear = Some((key.into(), name.into()));
            self
        }

        /// Put a button at the end of the field.
        pub fn trailing(mut self, element: rune::El) -> Self {
            self.line.trailing = Some(element);
            self
        }

        /// Word the errors for values that are unfinished or past a limit. The
        /// text is that of the limit. An [`error`](Self::error) of your own
        /// comes first.
        pub fn explain<T: Into<String>>(
            mut self,
            explain: impl Fn(leno_rune::date_field::Problem, &str) -> T + 'a,
        ) -> Self {
            self.line.explain = Some(Box::new(move |problem, limit| {
                explain(problem, limit).into()
            }));
            self
        }

        /// Restyle the box around the parts.
        pub fn style_box(mut self, style: super::style::Part<'a>) -> Self {
            self.box_style = Some(style);
            self
        }

        /// Fill the available width. `get` must return the same model as `model`,
        /// which updates itself. The handler hears of changes, focus and Return.
        pub fn build<S: 'static>(
            self,
            theme: super::style::Theme,
            model: &Model,
            get: impl Fn(&mut S) -> &mut Model + 'static,
            send: impl Fn(&mut S, Event, &mut rune::Tx) + 'static,
        ) -> rune::El {
            self.line
                .single(&theme, self.field, self.box_style, model, get, send)
        }

        /// A start and an end that read as one control. Typing and the arrow keys
        /// go from one to the other.
        pub fn build_range<S: 'static>(
            self,
            theme: super::style::Theme,
            start: &Model,
            end: &Model,
            get: impl Fn(&mut S, End) -> &mut Model + Clone + 'static,
            send: impl Fn(&mut S, End, Event, &mut rune::Tx) + Clone + 'static,
        ) -> rune::El {
            let models = [start, end];
            self.line
                .range(&theme, self.field, self.box_style, models, get, send)
        }
    };
}
pub(crate) use segment_options;
