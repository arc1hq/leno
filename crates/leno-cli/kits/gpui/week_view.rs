// SPDX-License-Identifier: MIT-0

//! The days of a week with their events. Store a [`Model`] in the view. It
//! holds what people do with the events, and the scrolling.

use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Div, FontFeatures, Hsla, SharedString, Stateful, StyleRefinement,
    Window, div, prelude::*, px, relative,
};
use leno_gpui::spans::{Handler, NEW, Options, Parts, Piece, Span};
use leno_gpui::{
    scroll_area::{Axis, Orientation},
    week::{DAYS, Week, describe},
};
pub use leno_gpui::{
    spans::{Notice, Spans as Model},
    week::{Change, Moment, Slot},
};

use super::{
    bar, icons, scroll_area,
    style::{Theme, halo, restyle, typography},
    theme::{DISABLED, FOCUS, SPACE, inner_radius},
};

/// The sheet of whole days and the one of hours.
const WHOLE: usize = 0;
const HOURS: usize = 1;

/// The minutes of an event that a click adds.
const CLICK: u16 = 60;
/// Where the view opens without working hours.
const MORNING: u16 = 8 * 60;

/// The colors of an event. Only the last four carry a hue.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Tone {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    /// The text, the fill over the panel and the edge.
    fn colors(self, t: &Theme) -> (Hsla, Hsla, Hsla) {
        match self {
            Self::Neutral => (t.ink, t.pressed, t.border),
            Self::Info => (t.info, t.info_soft, t.info_edge),
            Self::Success => (t.success, t.success_soft, t.success_edge),
            Self::Warning => (t.warning, t.warning_soft, t.warning_edge),
            Self::Danger => (t.error, t.error_soft, t.error_edge),
        }
    }
}

/// One column. Days are numbered so that the next day is one more, such as
/// days since 1970. The numbers decide the order and may skip a weekend.
#[derive(Clone, Debug)]
pub struct Day {
    number: i32,
    label: SharedString,
    name: SharedString,
}

impl Day {
    /// `label` is the heading, such as "Mon 6".
    pub fn new(number: i32, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            number,
            name: label.clone(),
            label,
        }
    }

    /// What a screen reader says for this day, such as "Monday 6 January".
    #[must_use]
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    key: SharedString,
    title: SharedString,
    slot: Slot,
    tone: Tone,
    locked: bool,
}

impl Event {
    /// An event may run over midnight, and start or end outside the view.
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>, slot: Slot) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            slot,
            tone: Tone::default(),
            locked: false,
        }
    }

    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Let people open the event but not change it.
    #[must_use]
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

type Take = Rc<dyn Fn(&Change, &mut Window, &mut App) -> Result<(), SharedString>>;
type Time = Rc<dyn Fn(u16) -> SharedString>;
type Label = Rc<dyn Fn(&str, &Slot) -> SharedString>;

/// Days beside each other, with a row for events that take whole days.
///
/// It fills the width and shows all hours. In a parent with a set height the
/// hours scroll instead.
#[must_use]
pub struct WeekView {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    days: Vec<Day>,
    events: Vec<Event>,
    step: u16,
    working: Option<(u16, u16)>,
    now: Option<Moment>,
    time: Time,
    label: Option<Label>,
    words: Option<leno_gpui::spans::Words>,
    hint: SharedString,
    new_title: SharedString,
    all_day: SharedString,
    change: Option<Take>,
    open: Option<leno_gpui::spans::Open>,
    disabled: bool,
    rtl: bool,
    heading_style: StyleRefinement,
    event_style: StyleRefinement,
}

impl WeekView {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            days: Vec::new(),
            events: Vec::new(),
            step: 15,
            working: None,
            now: None,
            time: Rc::new(|minute| format!("{:02}:{:02}", minute / 60 % 24, minute % 60).into()),
            label: None,
            words: None,
            hint: "Arrow keys go to an event. Enter opens it. Space picks it up to move it. N \
                   adds an event."
                .into(),
            new_title: "New event".into(),
            all_day: "All day".into(),
            change: None,
            open: None,
            disabled: false,
            rtl: false,
            heading_style: StyleRefinement::default(),
            event_style: StyleRefinement::default(),
        }
    }

    pub fn days(mut self, days: impl IntoIterator<Item = Day>) -> Self {
        self.days.extend(days);
        self
    }

    pub fn events(mut self, events: impl IntoIterator<Item = Event>) -> Self {
        self.events.extend(events);
        self
    }

    /// The minutes that times snap to. The default is 15.
    pub fn step(mut self, minutes: u16) -> Self {
        self.step = minutes.max(1);
        self
    }

    /// Shade the hours outside these, in minutes since midnight. The view opens
    /// at the first of them.
    pub fn working_hours(mut self, from: u16, to: u16) -> Self {
        self.working = Some((from, to));
        self
    }

    /// Mark the current time. Pass it again when it moves on.
    pub fn now(mut self, now: Moment) -> Self {
        self.now = Some(now);
        self
    }

    /// Write a time from its minutes since midnight. The default is "14:30".
    pub fn time(mut self, time: impl Fn(u16) -> SharedString + 'static) -> Self {
        self.time = Rc::new(time);
        self
    }

    /// Say what an event is and when, for a screen reader. This gets its title.
    /// The default is in English and uses the names of the days.
    pub fn label(mut self, label: impl Fn(&str, &Slot) -> SharedString + 'static) -> Self {
        self.label = Some(Rc::new(label));
        self
    }

    /// Word what a screen reader says after a change. This gets the label of
    /// the event. The default is in English.
    pub fn words(mut self, words: impl Fn(&Notice, &str) -> SharedString + 'static) -> Self {
        self.words = Some(Rc::new(words));
        self
    }

    /// What a screen reader says about the keys. The default is in English.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = hint.into();
        self
    }

    /// The title of an event while people place it. The default is "New event".
    pub fn new_title(mut self, title: impl Into<SharedString>) -> Self {
        self.new_title = title.into();
        self
    }

    /// The label of the row of whole days. The default is "All day".
    pub fn all_day(mut self, label: impl Into<SharedString>) -> Self {
        self.all_day = label.into();
        self
    }

    /// Take a change into your events, or return an error that says why not. A
    /// screen reader says the error. An empty one refuses in silence. Without
    /// this, people can only open events.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&Change, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        self.change = Some(Rc::new(on_change));
        self
    }

    /// Open the event with this key, after a click or Enter.
    pub fn on_open(mut self, on_open: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(on_open));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Order the days from right to left.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle the heading of every day.
    pub fn style_heading(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.heading_style = style(self.heading_style);
        self
    }

    /// Restyle the box of every event.
    pub fn style_event(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.event_style = style(self.event_style);
        self
    }

    pub fn build(self, model: &Model, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let t = self.theme;
        let m = t.metrics.week;
        let week = Week::new(self.days.iter().map(|day| day.number));
        let spans: Vec<_> = self
            .events
            .iter()
            .filter_map(|event| week.span(&event.key, &event.slot, event.locked))
            .collect();
        let (options, lanes) = self.options(&week, spans);
        let parts = model.layout(options, window, cx);
        let view = View {
            rows: f32::from(lanes),
            ringed: model.is_focus_visible(window),
            x: scrolled(model, Orientation::Horizontal),
            y: scrolled(model, Orientation::Vertical),
            reach: model.area().bar(Orientation::Horizontal).reach(),
            wide: m.day * float(self.days.len()),
            set: self,
            week,
            parts,
        };
        let radius = t.radii.xl;
        let key = view.set.key.clone();
        let tabular = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
        let bare = view.ringed && model.active().is_none();
        let disabled = view.set.disabled;
        let root = typography(div(), m.title)
            .id(key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .max_h_full()
            .p(px(m.inset))
            .rounded(px(radius))
            .bg(t.soft)
            .text_color(t.ink)
            .font_features(tabular)
            .when(disabled, |el| el.opacity(DISABLED));
        // A dimmed panel would show its shadow through its fill.
        let panel = div()
            .when(!disabled, |el| bar::key(el, &t))
            .bg(t.surface)
            .rounded(px(inner_radius(radius, m.inset)))
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_hidden()
            .child(view.whole_days())
            .child(view.hours(model));
        let root = root.child(view.header()).child(panel);
        let root = view.parts.root(root);
        root.when(bare, |el| el.child(halo(&t, radius)))
    }

    fn options(&self, week: &Week, spans: Vec<Span>) -> (Options, u16) {
        let m = self.theme.metrics.week;
        let today = self.now.and_then(|now| {
            let index = week.days().iter().position(|day| *day == now.day)?;
            u16::try_from(index).ok()
        });
        let from = self.working.map_or(MORNING, |(from, _)| from);
        let mut hours = week.hours(self.step, CLICK);
        hours.options.rtl = self.rtl;
        hours.least = f64::from(m.event / m.hour * 60.);
        hours.draws = true;
        hours.start = Some(f64::from(today.unwrap_or(0)) * 1440. + f64::from(from));
        let mut whole = week.whole_days();
        whole.options.rtl = self.rtl;
        whole.draws = true;
        // A free lane leaves room to add an event on a full day.
        let free = self.change.is_some() && !self.disabled;
        let lanes = lanes(&spans) + u16::from(free);
        whole.options.lanes = lanes.max(1);
        let lanes = whole.options.lanes;
        let change = self.change.clone().map(|take| -> Handler {
            let (week, events) = (week.clone(), self.events.clone());
            Rc::new(move |change, window, cx| {
                let before = find(&events, &change.span.id).map(|event| &event.slot);
                take(&week.change(change, before), window, cx)
            })
        });
        let options = Options {
            name: self.name.clone(),
            item: "event".into(),
            hint: self.hint.clone(),
            sheets: vec![whole, hours],
            spans,
            disabled: self.disabled,
            label: self.labels(week),
            words: self.words.clone(),
            change,
            open: self.open.clone(),
        };
        (options, lanes)
    }

    fn labels(&self, week: &Week) -> leno_gpui::spans::Label {
        let (week, events, days) = (week.clone(), self.events.clone(), self.days.clone());
        let (time, label) = (self.time.clone(), self.label.clone());
        let new = self.new_title.clone();
        Rc::new(move |span| {
            let event = find(&events, &span.id);
            let slot = week.slot(span, event.map(|event| &event.slot));
            let title = event.map_or(&new, |event| &event.title);
            if let Some(label) = &label {
                return label(title, &slot);
            }
            let day = |number| {
                let day = days.iter().find(|day| day.number == number)?;
                Some(day.name.to_string())
            };
            let when = describe(&slot, day, |minute| time(minute).to_string());
            format!("{title}, {when}").into()
        })
    }
}

fn find<'a>(events: &'a [Event], key: &str) -> Option<&'a Event> {
    events.iter().find(|event| event.key == key)
}

/// The most events that take the same whole day.
fn lanes(spans: &[Span]) -> u16 {
    let whole: Vec<_> = spans.iter().filter(|s| s.track == DAYS).cloned().collect();
    let lanes = leno_gpui::spans::stack_spans(&whole);
    let most = lanes.values().map(|lane| lane.lanes).max();
    u16::try_from(most.unwrap_or(0)).unwrap_or(u16::MAX)
}

/// How far the view has scrolled, without what its next layout takes back.
fn scrolled(model: &Model, orientation: Orientation) -> f32 {
    let area = model.area();
    let reach = area.bar(orientation).reach();
    area.offset(orientation).clamp(0., reach)
}

/// One render.
struct View {
    set: WeekView,
    week: Week,
    parts: Parts,
    rows: f32,
    ringed: bool,
    x: f32,
    y: f32,
    /// How far the days can scroll sideways.
    reach: f32,
    /// The least width of all days.
    wide: f32,
}

impl View {
    /// A line of cells over the days, beside the times. It follows the sideways
    /// scrolling of the hours.
    fn line(&self, label: impl IntoElement, days: impl IntoElement) -> Div {
        let days = div()
            .relative()
            .left(px(-self.x))
            .flex_none()
            .w_full()
            .min_w(px(self.wide))
            .h_full()
            .child(days);
        div()
            .flex()
            .flex_none()
            .when(self.set.rtl, Styled::flex_row_reverse)
            .w_full()
            .child(self.gutter().h_full().child(label))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .child(days),
            )
    }

    fn gutter(&self) -> Div {
        div()
            .relative()
            .flex_none()
            .w(px(self.set.theme.metrics.week.gutter))
            .overflow_hidden()
    }

    fn header(&self) -> Div {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let today = self.set.now.map(|now| now.day);
        let headings = self.week.days().iter().filter_map(|number| {
            let day = self.set.days.iter().find(|day| day.number == *number)?;
            let key = format!("{}-day-{number}", self.set.key);
            let cell = typography(div(), m.heading)
                .debug_selector(move || key)
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .items_center()
                .when(self.set.rtl, Styled::justify_end)
                .px(px(m.padding))
                .text_color(if today == Some(*number) {
                    t.ink
                } else {
                    t.muted
                });
            let text = div().min_w_0().truncate().child(day.label.clone());
            Some(restyle(cell, &self.set.heading_style).child(text))
        });
        let row = div()
            .flex()
            .when(self.set.rtl, Styled::flex_row_reverse)
            .size_full()
            .children(headings);
        self.line(div(), row).h(px(m.header))
    }

    fn whole_days(&self) -> Div {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let label = typography(div(), m.time)
            .absolute()
            .top_0()
            .w_full()
            .h(px(m.event + SPACE.tight * 2.))
            .flex()
            .items_center()
            .when_else(self.set.rtl, Styled::justify_start, Styled::justify_end)
            .px(px(m.padding))
            .text_color(t.muted)
            .child(div().min_w_0().truncate().child(self.set.all_day.clone()));
        let pieces = self.parts.pieces(WHOLE);
        let pieces = pieces.iter().map(|piece| self.event(WHOLE, piece, m.event));
        let key = format!("{}-all-day", self.set.key);
        let surface = div()
            .id("all-day")
            .debug_selector(move || key)
            .relative()
            .size_full();
        let surface = self.parts.surface(surface, WHOLE).children(pieces);
        let days = div()
            .relative()
            .size_full()
            .py(px(SPACE.tight))
            .children(self.seams())
            .child(surface);
        self.line(label, days)
            .h(px(m.event.mul_add(self.rows, SPACE.tight * 2. + 1.)))
            .border_b(px(1.))
            .border_color(t.border)
    }

    /// The lines between the days.
    fn seams(&self) -> Vec<Div> {
        let count = self.week.days().len();
        let seam = |at: usize| {
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(px(1.))
                .left(relative(float(at) / float(count)))
                .bg(self.set.theme.border)
        };
        // The one at the edge parts the days from the times.
        if self.set.rtl {
            // The last one is inside the edge, which clips.
            let edge = seam(count).ml(px(-1.));
            (1..count).map(seam).chain([edge]).collect()
        } else {
            (0..count).map(seam).collect()
        }
    }

    fn hours(&self, model: &Model) -> Div {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let height = m.hour * 24.;
        let key = format!("{}-hours", self.set.key);
        let pieces = self.parts.pieces(HOURS);
        let events = pieces.iter().map(|piece| {
            let [.., share] = piece.rect;
            self.event(HOURS, piece, share * height)
        });
        let surface = div()
            .id("hours")
            .debug_selector(move || key)
            .relative()
            .flex_none()
            .w_full()
            .min_w(px(self.wide))
            .h(px(height))
            .children(self.shades())
            .children((1..24_u16).map(|hour| {
                div()
                    .absolute()
                    .left_0()
                    .w_full()
                    .top(px(m.hour * f32::from(hour)))
                    .h(px(1.))
                    .bg(t.border)
            }))
            .children(self.seams());
        let surface = self.parts.surface(surface, HOURS);
        let surface = surface.children(events).children(self.now());
        let view = div().id("view").flex().items_start().size_full();
        let view = model.area().view(view.child(surface), Axis::Both);
        let bars = scroll_area::bars(t, model.area(), self.set.rtl, StyleRefinement::default());
        div()
            .flex()
            .when(self.set.rtl, Styled::flex_row_reverse)
            .w_full()
            .min_h_0()
            .child(self.times())
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(view)
                    .child(bars),
            )
    }

    /// Shade the hours outside the working hours.
    fn shades(&self) -> Vec<Div> {
        let Some((from, to)) = self.set.working else {
            return Vec::new();
        };
        let place = |minute: u16| f32::from(minute.min(1440)) / 1440.;
        let shade = |from: f32, to: f32| {
            div()
                .absolute()
                .left_0()
                .w_full()
                .top(relative(from))
                .h(relative((to - from).max(0.)))
                .bg(self.set.theme.soft)
        };
        vec![shade(0., place(from)), shade(place(to.max(from)), 1.)]
    }

    fn times(&self) -> Div {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let times = (1..24_u16).map(|hour| {
            typography(div(), m.time)
                .absolute()
                .top(px(m
                    .hour
                    .mul_add(f32::from(hour), -m.time.line_height / 2.)))
                .w_full()
                .flex()
                .when_else(self.set.rtl, Styled::justify_start, Styled::justify_end)
                .px(px(m.padding))
                .whitespace_nowrap()
                .text_color(t.muted)
                .child((self.set.time)(hour * 60))
        });
        self.gutter().child(
            div()
                .absolute()
                .left_0()
                .top(px(-self.y))
                .w_full()
                .h(px(m.hour * 24.))
                .children(times),
        )
    }

    fn now(&self) -> Option<Div> {
        let now = self.set.now?;
        let m = self.set.theme.metrics.week;
        let index = self.week.days().iter().position(|day| *day == now.day)?;
        let count = self.week.days().len();
        let column = if self.set.rtl {
            count - 1 - index
        } else {
            index
        };
        let color = self.set.theme.error;
        let key = format!("{}-now", self.set.key);
        let dot = div()
            .absolute()
            .top(px((1. - m.now) / 2.))
            .size(px(m.now))
            .rounded_full()
            .bg(color)
            .when_else(
                self.set.rtl,
                |el| el.right(px(-m.now / 2.)),
                |el| el.left(px(-m.now / 2.)),
            );
        let line = div()
            .debug_selector(move || key)
            .absolute()
            .top(relative(f32::from(now.minute.min(1440)) / 1440.))
            .left(relative(float(column) / float(count)))
            .w(relative(1. / float(count)))
            .h(px(1.))
            .bg(color)
            .child(dot);
        Some(line)
    }

    fn event(&self, sheet: usize, piece: &Piece, height: f32) -> Stateful<Div> {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let event = find(&self.set.events, &piece.span.id);
        let (ink, fill, edge) = event.map_or(Tone::Neutral, |event| event.tone).colors(t);
        let held = self.parts.action(piece);
        let radius = px(t.radii.sm);
        let upright = sheet == HOURS;
        // A piece that goes on elsewhere is open on that side.
        let (first, last) = (piece.starts, piece.ends);
        let (left, right) = if self.set.rtl {
            (last, first)
        } else {
            (first, last)
        };
        let round = |el: Div| {
            if upright {
                el.when(first, |el| el.rounded_t(radius))
                    .when(last, |el| el.rounded_b(radius))
            } else {
                el.when(left, |el| el.rounded_l(radius))
                    .when(right, |el| el.rounded_r(radius))
            }
        };
        let face = round(div())
            .absolute()
            .top(px(m.gap))
            .bottom(px(0.))
            .left(px(m.gap + 1.))
            .right(px(m.gap))
            .bg(t.surface)
            .when(held.is_some(), |el| el.shadow(vec![lift(t)]));
        let tint = round(div())
            .size_full()
            .overflow_hidden()
            .bg(fill)
            .border_color(edge)
            .map(|el| {
                if upright {
                    el.border_x(px(1.))
                        .when(first, |el| el.border_t(px(1.)))
                        .when(last, |el| el.border_b(px(1.)))
                } else {
                    el.border_y(px(1.))
                        .when(left, |el| el.border_l(px(1.)))
                        .when(right, |el| el.border_r(px(1.)))
                }
            })
            .px(px(m.padding - 1.))
            .text_color(ink);
        let tint =
            restyle(tint, &self.set.event_style).child(self.text(sheet, piece, event, height));
        let ring = (self.ringed && self.parts.is_active(piece)).then(|| {
            round(div())
                .absolute()
                .inset_0()
                .border(px(FOCUS.width))
                .border_color(t.focus)
        });
        let key = format!("{}-event-{}-{}", self.set.key, name(piece), piece.index);
        let hook = key.clone();
        let element = div()
            .id(SharedString::from(key))
            .debug_selector(move || hook)
            .child(face.child(tint).children(ring));
        self.parts.span(element, sheet, piece)
    }

    /// How much of an event lies before the view. Its title moves past that.
    fn hidden(&self, sheet: usize, piece: &Piece) -> f32 {
        let [x, y, wide, _] = piece.rect;
        let hidden = if sheet == HOURS {
            self.y - y * self.set.theme.metrics.week.hour * 24.
        } else if self.set.rtl {
            self.reach - self.x - (1. - x - wide) * self.wide
        } else {
            self.x - x * self.wide
        };
        hidden.max(0.)
    }

    /// The title and the time, on one line when the event is short.
    fn text(&self, sheet: usize, piece: &Piece, event: Option<&Event>, height: f32) -> AnyElement {
        let m = self.set.theme.metrics.week;
        let title = event.map_or(&self.set.new_title, |event| &event.title);
        let title = div()
            .min_w_0()
            .truncate()
            .when(self.set.rtl, Styled::text_right)
            .child(title.clone());
        let locked = event.is_some_and(|event| event.locked);
        let part = |part: &str| {
            let (key, name) = (&self.set.key, name(piece));
            format!("{key}-{part}-{name}-{}", piece.index)
        };
        let (named, lock) = (part("title"), part("lock"));
        let lock = locked.then(|| {
            let lock = div().debug_selector(move || lock).flex_none();
            lock.child(icons::LOCK.turned(m.time.size, 0.))
        });
        let title = div()
            .debug_selector(move || named)
            .flex()
            .when(self.set.rtl, Styled::flex_row_reverse)
            .min_w_0()
            .items_center()
            .gap(px(SPACE.tight))
            .child(title)
            .children(lock);
        let hidden = px(self.hidden(sheet, piece));
        let slot = self.week.slot(&piece.span, event.map(|event| &event.slot));
        if slot.all_day {
            return title
                .h_full()
                .when_else(self.set.rtl, |el| el.pr(hidden), |el| el.pl(hidden))
                .into_any_element();
        }
        let time = (self.set.time)(slot.start.minute);
        let two = m.title.line_height + m.time.line_height + SPACE.tight * 2.;
        let roomy = height - m.gap - 2. >= two;
        let time = if roomy {
            let end = (self.set.time)(slot.end.minute);
            SharedString::from(format!("{time} – {end}"))
        } else {
            time
        };
        let time = typography(div(), m.time)
            .truncate()
            .when(self.set.rtl, Styled::text_right)
            .child(time);
        let text = div().flex().size_full();
        if roomy {
            text.flex_col()
                .pt(px(SPACE.tight) + hidden.min(px(height - m.gap - 2. - two)))
                .child(title)
                .child(time.min_w_0())
                .into_any_element()
        } else {
            text.when(self.set.rtl, Styled::flex_row_reverse)
                .items_center()
                .gap(px(SPACE.inline))
                .child(title.flex_shrink(1.))
                .child(time.flex_shrink(1.).min_w_0())
                .into_any_element()
        }
    }
}

fn float(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

/// The name of an event in the keys of its elements.
fn name(piece: &Piece) -> &str {
    if piece.span.id == NEW {
        "new"
    } else {
        &piece.span.id
    }
}

/// The shadow of an event that a pointer or the keyboard holds.
fn lift(t: &Theme) -> BoxShadow {
    BoxShadow::new(px(0.), px(2.), t.popup_near).blur_radius(px(6.))
}
