// SPDX-License-Identifier: MIT-0

//! Months of days to pick one, several or a range from. Keep a [`Model`] in the
//! view and the [`Value`] beside it.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Div, FocusHandle, Focusable, FontFeatures, FontWeight, SharedString, Stateful,
    StyleRefinement, Window, div, prelude::*, px,
};
use leno_gpui::calendar::{Access, Options, Page, Parts};
pub use leno_gpui::calendar::{
    Date, DateRange, Day, ENGLISH, Event, Handler, Mark, Month, MonthOption, Names, Part, Rules,
    Status, Turn, Value, Way, Weekday, Weeks, week_number,
};

use super::{
    button::{ButtonKind, raised},
    controls::ButtonSize,
    icons::{CARET_LEFT, CARET_RIGHT},
    select::{self, Select},
    style::{Theme, restyle, typography},
    theme::{DISABLED, Density, FOCUS, SPACE, TYPE, inner_radius},
};

/// The most weeks of a month. Every month gets their height, so that nothing
/// below moves when it turns.
const WEEKS: f32 = 6.;

/// The months on show, the focused day and a half-picked range.
#[derive(Clone)]
pub struct Model {
    days: leno_gpui::calendar::Calendar,
    /// The months and the years to choose from, for each month on show.
    lists: Rc<RefCell<Vec<[select::Model; 2]>>>,
}

impl Model {
    /// It opens on the month of the selection, or else on today's.
    pub fn new(cx: &App) -> Self {
        Self {
            days: leno_gpui::calendar::Calendar::new(cx),
            lists: Rc::default(),
        }
    }

    fn lists(&self, at: u8, cx: &App) -> [select::Model; 2] {
        let mut lists = self.lists.borrow_mut();
        let at = usize::from(at);
        for next in lists.len()..=at {
            let id = |list: &str| match next {
                0 => list.to_owned(),
                _ => format!("{list}-{next}"),
            };
            lists.push(["month", "year"].map(|list| select::Model::new(id(list), cx)));
        }
        lists[at].clone()
    }

    /// The first month on show, once the calendar was drawn.
    pub fn month(&self) -> Option<Month> {
        self.days.month()
    }

    /// Show a month. Request a new frame after it.
    pub fn show(&self, month: Month) {
        self.days.show(month);
    }

    /// Show a day that was typed or set elsewhere. Request a new frame after it.
    pub fn reveal(&self, date: Date) {
        self.days.reveal(date);
    }

    /// Go back to the selection and drop a half-picked range.
    pub(crate) fn restart(&self) {
        self.days.restart();
        for list in self.lists.borrow().iter().flatten() {
            list.close();
        }
    }
}

impl Focusable for Model {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.days.focus_handle(cx)
    }
}

type Slot = Box<dyn Fn(&Day) -> Option<AnyElement>>;
type Describe = Box<dyn Fn(&Day) -> Option<SharedString>>;

/// A calendar as wide as its days. [`Rules`] say what can be picked and how many
/// months stand side by side.
#[must_use]
pub struct Calendar {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    pub(crate) rules: Rules<'static>,
    unavailable: Option<Rc<dyn Fn(Date) -> bool>>,
    names: &'static Names,
    week_numbers: bool,
    month_select: bool,
    rtl: bool,
    slot: Option<Slot>,
    describe: Option<Describe>,
    day_style: StyleRefinement,
}

impl Calendar {
    pub fn new(
        theme: Theme,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        rules: Rules<'static>,
    ) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            rules,
            unavailable: None,
            names: &ENGLISH,
            week_numbers: false,
            month_select: false,
            rtl: false,
            slot: None,
            describe: None,
            day_style: StyleRefinement::default(),
        }
    }

    /// Days that cannot be picked, for a check that owns its data. It adds to
    /// [`Rules::unavailable`].
    pub fn unavailable(mut self, taken: impl Fn(Date) -> bool + 'static) -> Self {
        self.unavailable = Some(Rc::new(taken));
        self
    }

    /// The words of another language. They are English otherwise.
    pub fn names(mut self, names: &'static Names) -> Self {
        self.names = names;
        self
    }

    /// Show the ISO number of each week in front of it.
    pub fn week_numbers(mut self, show: bool) -> Self {
        self.week_numbers = show;
        self
    }

    /// Choose the month and the year from two lists in the heading.
    pub fn month_select(mut self, show: bool) -> Self {
        self.month_select = show;
        self
    }

    /// Lay the days out from the right, and swap Left and Right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Put a dot, a price or the like under the number of a day. Every day gets the
    /// room for one line of small text.
    pub fn slot(mut self, slot: impl Fn(&Day) -> Option<AnyElement> + 'static) -> Self {
        self.slot = Some(Box::new(slot));
        self
    }

    /// Say what the slot of a day shows, for assistive technology.
    pub fn describe(mut self, text: impl Fn(&Day) -> Option<SharedString> + 'static) -> Self {
        self.describe = Some(Box::new(text));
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
    pub fn style_day(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.day_style = style(self.day_style);
        self
    }

    /// `on_change` gets each value that people pick. The calendar shows the one it
    /// gets on the next render, so the app may refuse.
    pub fn build(
        self,
        model: &Model,
        value: &Value,
        on_change: impl Fn(&Value, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let on = move |event: &Event, window: &mut Window, cx: &mut App| {
            if let Event::Change(value) = event {
                on_change(value, window, cx);
            }
        };
        self.bind(model, value, Rc::new(on), window, cx)
    }

    /// Both checks for unavailable days as one.
    pub(crate) fn taken(&self) -> Rc<dyn Fn(Date) -> bool> {
        let (rules, own) = (self.rules, self.unavailable.clone());
        Rc::new(move |date| (rules.unavailable)(date) || own.as_ref().is_some_and(|own| own(date)))
    }

    /// Whether people could pick this value now.
    pub(crate) fn allows(&self, value: &Value) -> bool {
        let rules = Rules {
            unavailable: &*self.taken(),
            ..self.rules
        };
        rules.allow(value)
    }

    pub(crate) fn bind(
        self,
        model: &Model,
        value: &Value,
        on: Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let options = Options {
            id: self.key.clone(),
            name: self.name.clone(),
            rules: self.rules,
            unavailable: self.unavailable.clone(),
            names: self.names,
            rtl: self.rtl,
            on,
        };
        let parts = model.days.layout(value, options, window, cx);
        let ranged = matches!(value, Value::Range(_));
        let header = self.header(model, &parts, window, cx);
        let pages = parts.pages().iter();
        let pages = pages.map(|page| self.page(&parts, page, ranged, window));
        let grid = self.line().gap(px(SPACE.card)).children(pages);
        let root = div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .self_start()
            .gap(px(SPACE.group))
            .p(px(SPACE.group))
            .text_color(self.theme.ink);
        let root = typography(root, self.theme.sizes().field);
        parts.root(root).child(header).child(parts.grid(grid))
    }

    /// A row in the reading direction.
    fn line(&self) -> Div {
        div().flex().when(self.rtl, Styled::flex_row_reverse)
    }

    /// GPUI dims each color by itself and not a group, so the parts do it one by one.
    /// A filled day would otherwise show through its number.
    fn dim(&self) -> f32 {
        if self.rules.status == Status::Disabled {
            DISABLED
        } else {
            1.
        }
    }

    fn cell(&self) -> f32 {
        self.theme.control().height
    }

    fn width(&self) -> f32 {
        (7. + f32::from(u8::from(self.week_numbers))) * self.cell()
    }

    /// How wide all of it is.
    pub(crate) fn full_width(&self) -> f32 {
        let months = f32::from(self.rules.months.max(1));
        months * (self.width() + SPACE.card) - SPACE.card + 2. * SPACE.group
    }

    fn day_height(&self) -> f32 {
        let slot = self.slot.as_ref().map_or(0., |_| TYPE.caption.line_height);
        self.cell() + slot
    }

    fn header(&self, model: &Model, parts: &Parts, window: &mut Window, cx: &mut App) -> Div {
        let last = parts.pages().len().saturating_sub(1);
        let mut line = self.line().gap(px(SPACE.card));
        for (place, page) in (0..).zip(parts.pages()) {
            let at = usize::from(place);
            let heading = if self.month_select {
                self.selects(model, parts, place, window, cx)
            } else {
                let text = self.names.heading(page.month, page.month);
                let title = div().truncate().font_weight(FontWeight::MEDIUM).child(text);
                let title = title.opacity(self.dim());
                div().min_w_0().child(parts.title(title, page.month))
            };
            let side = || div().flex_none().size(px(self.turn_size()));
            let button = |way| self.turn(parts, way).into_any_element();
            let back = if at == 0 {
                button(Way::Back)
            } else {
                side().into_any_element()
            };
            let ahead = if at == last {
                button(Way::Ahead)
            } else {
                side().into_any_element()
            };
            line = line.child(
                self.line()
                    .flex_none()
                    .w(px(self.width()))
                    .h(px(self.cell()))
                    .items_center()
                    .justify_between()
                    .child(back)
                    .child(heading)
                    .child(ahead),
            );
        }
        line
    }

    fn turn_size(&self) -> f32 {
        self.turn_button().metrics(&self.theme).height
    }

    fn turn_button(&self) -> ButtonSize {
        match self.theme.density {
            Density::Regular => ButtonSize::Sm,
            Density::Compact => ButtonSize::Xs,
        }
    }

    fn turn(&self, parts: &Parts, way: Way) -> Stateful<Div> {
        let t = &self.theme;
        let size = self.turn_button().metrics(t);
        let icon = match (way, self.rtl) {
            (Way::Back, false) | (Way::Ahead, true) => &CARET_LEFT,
            (Way::Ahead, false) | (Way::Back, true) => &CARET_RIGHT,
        };
        let face = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size.height))
            .rounded(px(size.radius))
            .cursor_default()
            .child(icon.draw(t.control().icon, t.ink));
        let status = parts.turn_status(way);
        raised(parts.turn(face, way), t, ButtonKind::Ghost, status)
    }

    /// The lists of months and years for one month on show. They share the room
    /// between the buttons.
    fn selects(
        &self,
        model: &Model,
        parts: &Parts,
        at: u8,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = self.theme;
        let room = self.width() - 2. * self.turn_size() - 2. * SPACE.tight - SPACE.inline;
        // Week numbers make room, but the lists need no more.
        let width = (room / 2.).min(2.5 * self.cell());
        let disabled = self.rules.status == Status::Disabled;
        let [months, years] = model.lists(at, cx);
        let mut list = |model: &select::Model,
                        name: &str,
                        options: Vec<MonthOption>,
                        label: &dyn Fn(Month) -> SharedString| {
            let key = |month: Month| SharedString::from(month.to_string());
            let items = options.iter().map(|option| {
                select::Item::new(key(option.month), label(option.month)).enabled(option.enabled)
            });
            let items: Vec<_> = items.collect();
            let current = options.iter().find(|option| option.current);
            let current = current.map(|option| key(option.month));
            let parts = parts.clone();
            Select::new(t, name.to_owned())
                .width(width)
                .disabled(disabled)
                .style_trigger(|s| {
                    let s = s.pl(px(SPACE.stack)).pr(px(SPACE.inline));
                    s.gap(px(SPACE.tight)).font_weight(FontWeight::MEDIUM)
                })
                .build(
                    model,
                    &items,
                    current.as_deref(),
                    move |chosen, window, cx| {
                        let chosen = options.iter().find(|option| key(option.month) == *chosen);
                        if let Some(option) = chosen {
                            parts.show(option.month, at, window, cx);
                        }
                    },
                    window,
                    cx,
                )
        };
        let names = self.names;
        let month = list(
            &months,
            names.part(Part::Month),
            parts.month_options(at),
            &|month| names.month_short(month.number()).to_owned().into(),
        );
        let year = list(
            &years,
            names.part(Part::Year),
            parts.year_options(at),
            &|month| month.year().to_string().into(),
        );
        self.line().gap(px(SPACE.inline)).child(month).child(year)
    }

    fn page(&self, parts: &Parts, page: &Page, ranged: bool, window: &Window) -> Stateful<Div> {
        let t = &self.theme;
        let small = |el: Div| {
            typography(
                el.flex()
                    .flex_none()
                    .justify_center()
                    .w(px(self.cell()))
                    .text_color(t.muted.opacity(self.dim())),
                TYPE.small,
            )
        };
        let corner = self.week_numbers.then(|| small(div()));
        let weekdays = self.rules.first_weekday.week().map(|weekday| {
            let name = self.names.weekday_short(weekday).to_owned();
            parts.weekday(small(div().child(name)), weekday)
        });
        let weekdays = self
            .line()
            .pb(px(SPACE.inline - SPACE.tight))
            .children(corner)
            .children(weekdays);
        let weeks = page.weeks.iter().enumerate().map(|(row, week)| {
            let number = self.week_numbers.then(|| {
                let face = small(div()).h(px(self.cell())).items_center();
                let Some(number) = week_number(week) else {
                    return face.into_any_element();
                };
                let face = face.font_features(tabular()).child(number.to_string());
                parts.number(face, number).into_any_element()
            });
            let days = (0..7).map(|at| match &week[at] {
                Some(day) => {
                    let next = |at: Option<usize>| {
                        at.and_then(|at| week.get(at)).is_some_and(Option::is_some)
                    };
                    let ends = (!next(at.checked_sub(1)), !next(at.checked_add(1)));
                    self.day(parts, day, ranged, ends, window)
                        .into_any_element()
                }
                None => self.place().into_any_element(),
            });
            parts.week(self.line().children(number).children(days), row)
        });
        let head = TYPE.small.line_height + SPACE.inline - SPACE.tight;
        let body = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.width()))
            .h(px(head + WEEKS * self.day_height()))
            .child(parts.weekdays(weekdays))
            .children(weeks);
        parts.month(body, page.month)
    }

    fn place(&self) -> Div {
        div()
            .relative()
            .flex_none()
            .w(px(self.cell()))
            .h(px(self.day_height()))
    }

    /// `ends` tells whether the row begins and ends with this day.
    fn day(
        &self,
        parts: &Parts,
        day: &Day,
        ranged: bool,
        ends: (bool, bool),
        window: &Window,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let radius = t.radii.lg;
        let filled = matches!(day.mark, Mark::Selected | Mark::Start | Mark::End);
        let within = day.mark == Mark::Middle;
        let band = ranged && matches!(day.mark, Mark::Start | Mark::Middle | Mark::End);
        let starts = day.mark == Mark::Start || ends.0;
        let stops = day.mark == Mark::End || ends.1;
        let (left, right) = if self.rtl {
            (stops, starts)
        } else {
            (starts, stops)
        };
        let ink = if filled {
            t.on_accent
        } else if day.outside {
            t.muted
        } else {
            t.ink
        };
        let shown = match day.access {
            Access::Open => 1.,
            Access::Unavailable | Access::Refused | Access::OutOfBounds | Access::Disabled => {
                DISABLED
            }
        };
        let open = day.access == Access::Open && self.rules.status == Status::Enabled;
        let number = div()
            .flex()
            .items_center()
            .justify_center()
            .h(px(self.cell()))
            .when(day.today, |el| el.font_weight(FontWeight::MEDIUM))
            .when(day.access == Access::Unavailable, Styled::line_through)
            .child(day.date.day().to_string());
        let slot = self.slot.as_ref().map(|slot| {
            let line = div()
                .flex()
                .justify_center()
                .h(px(TYPE.caption.line_height))
                // Close to the number, and clear of the edge below.
                .mt(px(-SPACE.inline))
                .mb(px(SPACE.inline))
                .overflow_hidden()
                .text_color(if filled { t.on_accent } else { t.muted });
            typography(line, TYPE.caption).children(slot(day))
        });
        let face = div()
            .size_full()
            .flex()
            .flex_col()
            .when(!within, |el| el.rounded(px(radius)))
            .text_color(ink)
            .font_features(tabular())
            .cursor_default()
            .when(day.today && !filled && !within, |el| {
                el.bg(t.item_highlight)
            })
            // The number of a filled day stays at full strength, to be readable.
            .when(filled, |el| el.bg(t.accent.opacity(shown)))
            .when(open && !filled, |el| el.hover(|s| s.bg(t.item_highlight)))
            .when(!filled, |el| el.opacity(shown));
        let face = restyle(face, &self.day_style).child(number).children(slot);
        let cell = self
            .place()
            .when(band, |el| {
                el.bg(t.item_highlight.opacity(self.dim()))
                    .when(left, |el| el.rounded_l(px(radius)))
                    .when(right, |el| el.rounded_r(px(radius)))
            })
            .child(face)
            .when(parts.is_lit(day, window), |el| el.child(self.ring(filled)));
        let text = self.describe.as_ref().and_then(|text| text(day));
        parts
            .day(cell, day)
            .when_some(text, Stateful::aria_description)
    }

    /// The days touch, so the ring stays inside its day.
    fn ring(&self, filled: bool) -> Div {
        let t = &self.theme;
        let ring = |width: f32, inset: f32| {
            div()
                .absolute()
                .inset(px(inset))
                .rounded(px(inner_radius(t.radii.lg, inset)))
                .border(px(width))
        };
        let gap = ring(FOCUS.width / 2., FOCUS.width).border_color(t.on_accent);
        div()
            .absolute()
            .inset_0()
            .child(ring(FOCUS.width, 0.).border_color(t.focus))
            .when(filled, |el| el.child(gap))
    }
}

fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}
