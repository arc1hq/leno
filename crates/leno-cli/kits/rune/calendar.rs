// SPDX-License-Identifier: MIT-0

//! Months of days to pick one, several or a range from. Keep a [`Model`] in the app.

use super::button::{ButtonKind, raised};
use super::controls::ButtonSize;
use super::icons;
use super::select::{self, Select};
use super::style::{Part as Style, Theme, label, restyle, text_style};
use super::theme::{DISABLED, Density, FOCUS, SPACE, TYPE, Text};
use leno_rune::calendar::{self as days, Access, Input, Page, Parts};
use rune::{El, Spring, Transition, Tx, col, el, icon, row, text};

pub use leno_rune::calendar::{
    Date, DateRange, Day, ENGLISH, Mark, Month, MonthOption, Names, Options, Part, Rules, Status,
    Turn, Value, Way, Weekday, Weeks, week_number,
};

/// The most weeks of a month. Every month gets their height, so that nothing below
/// moves when it turns.
const WEEKS: f32 = 6.0;

/// What people did. Pass it to [`Model::on`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Days(Input),
    /// The list of months in the heading of a month on show, counted from 0.
    Month(u8, select::Input),
    /// The list of years in such a heading.
    Year(u8, select::Input),
}

/// The value, the months on show, the focused day and a half-picked range.
#[derive(Clone, Debug)]
pub struct Model {
    days: days::Model,
    /// The months and the years to choose from, for each month on show.
    lists: Vec<[select::Model; 2]>,
}

impl Model {
    /// It opens on the month of the selection, or else on today's.
    pub fn new(value: Value, rules: &Rules<'_>) -> Self {
        Self {
            days: days::Model::new(value, rules),
            lists: Vec::new(),
        }
    }

    pub fn value(&self) -> &Value {
        self.days.value()
    }

    pub fn set_value(&mut self, value: Value) {
        self.days.set_value(value);
    }

    /// The first month on show.
    pub fn month(&self) -> Month {
        self.days.month()
    }

    /// Show a month.
    pub fn show(&mut self, month: Month) {
        self.days.show(month);
    }

    /// Show a day that was typed or set elsewhere.
    pub fn reveal(&mut self, date: Date, rules: &Rules<'_>) {
        self.days.reveal(date, rules);
    }

    /// Go back to the selection and drop a half-picked range.
    pub(crate) fn restart(&mut self, rules: &Rules<'_>) {
        self.days.restart(rules);
        self.lists.clear();
    }

    /// Returns whether the value changed. Put the last one back with
    /// [`set_value`](Self::set_value) to refuse it.
    pub fn on(&mut self, event: Event, options: &Options<'_>, tx: &mut Tx) -> bool {
        self.input(event, options, tx).changed
    }

    pub(crate) fn input(
        &mut self,
        event: Event,
        options: &Options<'_>,
        tx: &mut Tx,
    ) -> days::Outcome {
        let (list, at, input) = match event {
            Event::Days(input) => return self.days.on(input, options, tx),
            Event::Month(at, input) => (List::Month, at, input),
            Event::Year(at, input) => (List::Year, at, input),
        };
        if at >= options.rules.months.max(1) {
            return days::Outcome::default();
        }
        let choices = list.choices(&self.days.parts(options), at, options.names);
        let place = usize::from(at);
        if self.lists.len() <= place {
            self.lists.resize_with(place + 1, Default::default);
        }
        let [months, years] = &mut self.lists[place];
        let model = match list {
            List::Month => months,
            List::Year => years,
        };
        let items = items(&choices);
        let chosen = select::update(model, &list.key(options.id, at), &items, input, tx);
        match chosen.and_then(|index| choices.get(index)) {
            Some((option, _)) => {
                let month = option.month;
                self.days.on(Input::Show { month, at }, options, tx)
            }
            None => days::Outcome::default(),
        }
    }
}

/// Small text for the slot of a day, in a color that stays readable when the day is
/// selected.
pub fn note(theme: &Theme, day: &Day, text: impl Into<String>) -> El {
    let ink = if is_filled(day) {
        theme.on_accent
    } else {
        theme.muted
    };
    label(text, TYPE.caption, ink)
}

fn is_filled(day: &Day) -> bool {
    matches!(day.mark, Mark::Selected | Mark::Start | Mark::End)
}

/// A list in the heading.
#[derive(Clone, Copy)]
enum List {
    Month,
    Year,
}

type Choices = Vec<(MonthOption, String)>;

impl List {
    fn key(self, id: &str, at: u8) -> String {
        let list = match self {
            Self::Month => "month",
            Self::Year => "year",
        };
        match at {
            0 => format!("{id}-{list}"),
            _ => format!("{id}-{list}-{at}"),
        }
    }

    fn choices(self, parts: &Parts<'_>, at: u8, names: &Names) -> Choices {
        let label = |option: MonthOption| {
            let name = match self {
                Self::Month => names.month_short(option.month.number()).to_owned(),
                Self::Year => option.month.year().to_string(),
            };
            (option, name)
        };
        let options = match self {
            Self::Month => parts.month_options(at),
            Self::Year => parts.year_options(at),
        };
        options.into_iter().map(label).collect()
    }
}

fn items(choices: &Choices) -> Vec<select::Item<'_>> {
    choices
        .iter()
        .map(|(option, name)| select::Item {
            enabled: option.enabled,
            label: name,
            chosen: option.current,
        })
        .collect()
}

type Slot<'a> = &'a dyn Fn(&Day) -> Option<El>;
type Describe<'a> = &'a dyn Fn(&Day) -> Option<String>;

/// A calendar as wide as its days. The [`Rules`] in its options say what can be picked
/// and how many months stand side by side. It follows the direction of the view.
#[must_use]
pub struct Calendar<'a> {
    theme: Theme,
    name: &'a str,
    options: &'a Options<'a>,
    week_numbers: bool,
    month_select: bool,
    slot: Option<Slot<'a>>,
    describe: Option<Describe<'a>>,
    day_style: Option<Style<'a>>,
}

impl<'a> Calendar<'a> {
    /// Pass the same options to [`Model::on`].
    pub fn new(theme: Theme, name: &'a str, options: &'a Options<'a>) -> Self {
        Self {
            theme,
            name,
            options,
            week_numbers: false,
            month_select: false,
            slot: None,
            describe: None,
            day_style: None,
        }
    }

    /// Show the ISO number of each week in front of it.
    pub fn week_numbers(mut self, show: bool) -> Self {
        self.week_numbers = show;
        self
    }

    /// Choose the month and the year from two lists in the heading. Mount the
    /// calendar inside an overlay root for it.
    pub fn month_select(mut self, show: bool) -> Self {
        self.month_select = show;
        self
    }

    /// Put a dot, a price or the like under the number of a day. Every day gets the
    /// room for one line of small text. Draw words with [`note`].
    pub fn slot(mut self, slot: Slot<'a>) -> Self {
        self.slot = Some(slot);
        self
    }

    /// Say what the slot of a day shows, for assistive technology.
    pub fn describe(mut self, text: Describe<'a>) -> Self {
        self.describe = Some(text);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Restyle every day.
    pub fn style_day(mut self, style: Style<'a>) -> Self {
        self.day_style = Some(style);
        self
    }

    /// Pass every event to [`Model::on`] with the same options.
    pub fn build<S: 'static>(
        self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let parts = model.days.parts(self.options);
        let pages = parts.pages();
        let input = {
            let send = send.clone();
            move |s: &mut S, input, tx: &mut Tx| send(s, Event::Days(input), tx)
        };
        let ranged = matches!(model.value(), Value::Range(_));
        let grid = still(row()).gap(SPACE.card).children(
            pages
                .iter()
                .map(|page| self.page(&parts, page, ranged, &input)),
        );
        let grid = self.dim(grid);
        let root = still(col())
            .self_start()
            .gap(SPACE.group)
            .padding(SPACE.group)
            .child(self.header(model, &parts, &pages, &input, &send))
            .child(parts.grid(grid, input.clone()));
        parts.root(root, self.name, input)
    }

    /// Dim what does not do it by itself while the calendar is disabled.
    fn dim(&self, part: El) -> El {
        if self.options.rules.status == Status::Disabled {
            part.opacity(DISABLED)
        } else {
            part
        }
    }

    fn cell(&self) -> f32 {
        self.theme.control().height
    }

    fn width(&self) -> f32 {
        (7.0 + f32::from(u8::from(self.week_numbers))) * self.cell()
    }

    /// How wide all of it is.
    pub(crate) fn full_width(&self) -> f32 {
        let months = f32::from(self.options.rules.months.max(1));
        months * (self.width() + SPACE.card) - SPACE.card + 2.0 * SPACE.group
    }

    fn day_height(&self) -> f32 {
        let slot = self.slot.map_or(0.0, |_| TYPE.caption.line_height);
        self.cell() + slot
    }

    fn strong(&self) -> Text {
        Text {
            weight: TYPE.action.weight,
            ..self.theme.sizes().field
        }
    }

    fn header<S: 'static>(
        &self,
        model: &Model,
        parts: &Parts<'_>,
        pages: &[Page],
        input: &(impl Fn(&mut S, Input, &mut Tx) + Clone + 'static),
        send: &(impl Fn(&mut S, Event, &mut Tx) + Clone + 'static),
    ) -> El {
        let last = pages.len().saturating_sub(1);
        let side = self.turn_button().metrics(&self.theme).height;
        let headings = (0..).zip(pages).map(|(place, page)| {
            let at = usize::from(place);
            let heading = if self.month_select {
                self.selects(model, parts, place, send)
            } else {
                let name = self.options.names.heading(page.month, page.month);
                let title = label(name, self.strong(), self.theme.ink).truncate();
                parts.title(self.dim(title.min_w(0.0)), page.month)
            };
            let button = |shown, way| {
                if shown {
                    self.turn(parts, way, input)
                } else {
                    el().size(side, side)
                }
            };
            still(row())
                .w(self.width())
                .h(self.cell())
                .center_y()
                .justify_between()
                .child(button(at == 0, Way::Back))
                .child(heading)
                .child(button(at == last, Way::Ahead))
        });
        still(row()).gap(SPACE.card).children(headings)
    }

    fn turn_button(&self) -> ButtonSize {
        match self.theme.density {
            Density::Regular => ButtonSize::Sm,
            Density::Compact => ButtonSize::Xs,
        }
    }

    fn turn<S: 'static>(
        &self,
        parts: &Parts<'_>,
        way: Way,
        send: &(impl Fn(&mut S, Input, &mut Tx) + Clone + 'static),
    ) -> El {
        let t = self.theme;
        let size = self.turn_button().metrics(&t);
        let glyph = match way {
            Way::Back => &icons::CARET_LEFT,
            Way::Ahead => &icons::CARET_RIGHT,
        };
        let face = row()
            .center()
            .size(size.height, size.height)
            .radius(size.radius)
            .child(
                icon(glyph, t.control().icon)
                    .color(t.ink)
                    .mirror_in_rtl()
                    .a11y_hidden(),
            );
        let face = raised(face, t, ButtonKind::Ghost, parts.turn_status(way));
        parts.turn(face, way, send.clone())
    }

    /// The lists of months and years for one month on show. They share the room
    /// between the buttons.
    fn selects<S: 'static>(
        &self,
        model: &Model,
        parts: &Parts<'_>,
        at: u8,
        send: &(impl Fn(&mut S, Event, &mut Tx) + Clone + 'static),
    ) -> El {
        let side = self.turn_button().metrics(&self.theme).height;
        let room = self.width() - 2.0 * side - 2.0 * SPACE.tight - SPACE.inline;
        // Week numbers make room, but the lists need no more.
        let width = (room / 2.0).min(2.5 * self.cell());
        let names = self.options.names;
        let trim = |face: El| face.pl(SPACE.stack).pr(SPACE.inline).gap(SPACE.tight);
        let list = |list: List, name: &str, model: &select::Model| {
            let choices = list.choices(parts, at, names);
            let send = send.clone();
            Select::new(&list.key(self.options.id, at), name)
                .width(width)
                .disabled(self.options.rules.status == Status::Disabled)
                .style_trigger(&trim)
                .build(
                    self.theme,
                    model,
                    &items(&choices),
                    move |s: &mut S, input, tx: &mut Tx| {
                        let event = match list {
                            List::Month => Event::Month(at, input),
                            List::Year => Event::Year(at, input),
                        };
                        send(s, event, tx);
                    },
                )
        };
        let [months, years] = model
            .lists
            .get(usize::from(at))
            .cloned()
            .unwrap_or_default();
        still(row())
            .gap(SPACE.inline)
            .child(list(List::Month, names.part(Part::Month), &months))
            .child(list(List::Year, names.part(Part::Year), &years))
    }

    fn page<S: 'static>(
        &self,
        parts: &Parts<'_>,
        page: &Page,
        ranged: bool,
        send: &(impl Fn(&mut S, Input, &mut Tx) + Clone + 'static),
    ) -> El {
        let cell = self.cell();
        let small = |name: String| {
            let name = text(name)
                .font(text_style(TYPE.small).features("'tnum' 1"))
                .color(self.theme.muted);
            row().w(cell).center().child(name.a11y_hidden())
        };
        let corner = self.week_numbers.then(|| el().w(cell));
        let weekdays = self.options.rules.first_weekday.week().map(|weekday| {
            let name = self.options.names.weekday_short(weekday).to_owned();
            parts.weekday(small(name), weekday)
        });
        let weekdays = still(row())
            .h(TYPE.small.line_height + SPACE.inline - SPACE.tight)
            .items_start()
            .children(corner)
            .children(weekdays);
        let weeks = page.weeks.iter().map(|week| {
            let number = self.week_numbers.then(|| match week_number(week) {
                Some(number) => parts.number(small(number.to_string()).h(cell), number),
                None => el().w(cell),
            });
            let days = (0..7).map(|at| match &week[at] {
                Some(day) => {
                    let next = |at: Option<usize>| {
                        at.and_then(|at| week.get(at)).is_some_and(Option::is_some)
                    };
                    let ends = (!next(at.checked_sub(1)), !next(at.checked_add(1)));
                    self.day(parts, day, ranged, ends, send)
                }
                None => el().size(cell, self.day_height()),
            });
            parts.week(still(row()).children(number).children(days))
        });
        let head = TYPE.small.line_height + SPACE.inline - SPACE.tight;
        let body = still(col())
            .w(self.width())
            .h(head + WEEKS * self.day_height())
            .child(parts.weekdays(weekdays))
            .children(weeks);
        parts.month(body, page.month)
    }

    /// `ends` tells whether the row begins and ends with this day.
    fn day<S: 'static>(
        &self,
        parts: &Parts<'_>,
        day: &Day,
        ranged: bool,
        ends: (bool, bool),
        send: &(impl Fn(&mut S, Input, &mut Tx) + Clone + 'static),
    ) -> El {
        let t = &self.theme;
        let cell = self.cell();
        let radius = t.radii.lg;
        let filled = is_filled(day);
        let within = day.mark == Mark::Middle;
        let band = ranged && matches!(day.mark, Mark::Start | Mark::Middle | Mark::End);
        let ink = if filled {
            t.on_accent
        } else if day.outside {
            t.muted
        } else {
            t.ink
        };
        let font = if day.today {
            self.strong()
        } else {
            t.sizes().field
        };
        let number = day.date.day().to_string();
        let end = number.len();
        let mut number = text(number)
            .font(text_style(font).features("'tnum' 1"))
            .color(ink)
            .a11y_hidden();
        if day.access == Access::Unavailable {
            number = number.strike(0, end, None);
        }
        let mut face = still(col())
            .w_full()
            .h_full()
            .child(row().w_full().h(cell).center().child(number));
        if let Some(slot) = self.slot {
            let line = row()
                .w_full()
                .h(TYPE.caption.line_height)
                .center()
                // Close to the number, and clear of the edge below.
                .mt(-SPACE.inline)
                .clip_x()
                .a11y_hidden();
            face = face.child(line.children(slot(day)));
        }
        if !within {
            face = face.radius(radius);
        }
        if filled {
            face = face.fill(t.accent);
        } else {
            if day.today && !within {
                face = face.fill(t.item_highlight);
            }
            if day.access == Access::Open && self.options.rules.status == Status::Enabled {
                face = face.hover_tracks_bounds().hover_fill(t.item_highlight);
            }
        }
        if matches!(
            day.access,
            Access::Unavailable | Access::Refused | Access::OutOfBounds
        ) {
            face = face.opacity(DISABLED);
        }
        let face = restyle(face, self.day_style);
        let mut place = still(el()).size(cell, self.day_height()).radius(radius);
        if band {
            let first = if day.mark == Mark::Start || ends.0 {
                radius
            } else {
                0.0
            };
            let last = if day.mark == Mark::End || ends.1 {
                radius
            } else {
                0.0
            };
            place = place
                .fill(t.item_highlight)
                .corners([first, last, last, first]);
        }
        place = place.child(face);
        if day.stop {
            place = place.child(self.ring(filled));
        }
        if let Some(text) = self.describe.and_then(|text| text(day)) {
            place = place.description(text);
        }
        parts.day(place, day, send.clone())
    }

    /// The days touch, so the ring stays inside its day.
    fn ring(&self, filled: bool) -> El {
        let t = &self.theme;
        let grid = days::grid_key(self.options.id);
        let ring = |inset: f32, width: f32, color| {
            el().pin(Some(inset), Some(inset), Some(inset), Some(inset))
                .radius(t.radii.lg - inset)
                .focus_ring_for(grid.as_str(), width, -width, color)
                .a11y_hidden()
        };
        let outer = ring(0.0, FOCUS.width, t.focus);
        if filled {
            outer.child(ring(FOCUS.width, FOCUS.width / 2.0, t.on_accent))
        } else {
            outer
        }
    }
}

/// Days come and go with every month, so none of them fades or glides.
fn still(part: El) -> El {
    part.transition(Transition::none()).motion(Spring::NONE)
}
