// SPDX-License-Identifier: MIT-0

//! The days of a week with their events. Keep a [`Model`] in app state. It
//! holds what people do with the events, and the scrolling.

use super::bar;
use super::icons;
use super::scroll_area::bars;
use super::style::{Theme, disable_if, text_style};
use super::theme::{self, FOCUS, SPACE, inner_radius};
use leno_rune::scroll_area::Axis;
use leno_rune::spans::{
    Handler, Inset, Label, Open, Parts, Piece, Span, Spans, Words, stack_spans, view_key,
};
use leno_rune::week::{DAYS, Week, describe};
use rune::{Color, El, Shadow, Spring, Tx, col, el, icon, row, text};
use std::rc::Rc;

pub use leno_rune::spans::{Model, Notice};
pub use leno_rune::week::{Change, Moment, Slot};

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
    fn colors(self, t: &Theme) -> (Color, Color, Color) {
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
    label: String,
    name: String,
}

impl Day {
    /// `label` is the heading, such as "Mon 6".
    pub fn new(number: i32, label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            number,
            name: label.clone(),
            label,
        }
    }

    /// What a screen reader says for this day, such as "Monday 6 January".
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    key: String,
    title: String,
    slot: Slot,
    tone: Tone,
    locked: bool,
}

impl Event {
    /// An event may run over midnight, and start or end outside the view.
    pub fn new(key: impl Into<String>, title: impl Into<String>, slot: Slot) -> Self {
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

type Take<S> = Rc<dyn Fn(&mut S, &Change, &mut Tx) -> Result<(), String>>;
type Name = Rc<dyn Fn(&str, &Slot) -> String>;
type Style = Rc<dyn Fn(El) -> El>;

/// Days beside each other, with a row for events that take whole days.
///
/// It fills the width and shows all hours. In a parent with a set height the
/// hours scroll instead.
#[must_use]
pub struct WeekView<S> {
    theme: Theme,
    key: String,
    name: String,
    days: Vec<Day>,
    events: Vec<Event>,
    step: u16,
    working: Option<(u16, u16)>,
    now: Option<Moment>,
    time: Rc<dyn Fn(u16) -> String>,
    label: Option<Name>,
    words: Option<Words>,
    hint: String,
    new_title: String,
    all_day: String,
    change: Option<Take<S>>,
    open: Option<Open<S>>,
    disabled: bool,
    heading_style: Option<Style>,
    event_style: Option<Style>,
}

impl<S: 'static> WeekView<S> {
    pub fn new(theme: Theme, key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            days: Vec::new(),
            events: Vec::new(),
            step: 15,
            working: None,
            now: None,
            time: Rc::new(|minute| format!("{:02}:{:02}", minute / 60 % 24, minute % 60)),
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
            heading_style: None,
            event_style: None,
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
    pub fn time(mut self, time: impl Fn(u16) -> String + 'static) -> Self {
        self.time = Rc::new(time);
        self
    }

    /// Say what an event is and when, for a screen reader. This gets its title.
    /// The default is in English and uses the names of the days.
    pub fn label(mut self, label: impl Fn(&str, &Slot) -> String + 'static) -> Self {
        self.label = Some(Rc::new(label));
        self
    }

    /// Word what a screen reader says after a change. This gets the label of
    /// the event. The default is in English.
    pub fn words(mut self, words: impl Fn(&Notice, &str) -> String + 'static) -> Self {
        self.words = Some(Rc::new(words));
        self
    }

    /// What a screen reader says about the keys. The default is in English.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// The title of an event while people place it. The default is "New event".
    pub fn new_title(mut self, title: impl Into<String>) -> Self {
        self.new_title = title.into();
        self
    }

    /// The label of the row of whole days. The default is "All day".
    pub fn all_day(mut self, label: impl Into<String>) -> Self {
        self.all_day = label.into();
        self
    }

    /// Take a change into your events, or return an error that says why not. A
    /// screen reader says the error. An empty one refuses in silence. Without
    /// this, people can only open events.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut S, &Change, &mut Tx) -> Result<(), String> + 'static,
    ) -> Self {
        self.change = Some(Rc::new(on_change));
        self
    }

    /// Open the event with this key, after a click or Enter.
    pub fn on_open(mut self, on_open: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.open = Some(Rc::new(on_open));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle the heading of every day.
    pub fn style_heading(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.heading_style = Some(Rc::new(style));
        self
    }

    /// Restyle the box of every event.
    pub fn style_event(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.event_style = Some(Rc::new(style));
        self
    }

    pub fn build(self, model: &Model, get: impl Fn(&mut S) -> &mut Model + 'static) -> El {
        let t = self.theme;
        let m = t.metrics.week;
        let week = Week::new(self.days.iter().map(|day| day.number));
        let spans: Vec<_> = self
            .events
            .iter()
            .filter_map(|event| week.span(&event.key, &event.slot, event.locked))
            .collect();
        let free = self.change.is_some() && !self.disabled;
        // A free lane leaves room to add an event on a full day.
        let lanes = (lanes(&spans) + u16::from(free)).max(1);
        let high = m.event.mul_add(f32::from(lanes), SPACE.tight * 2.0 + LINE);
        let inset = Inset {
            top: high,
            left: m.gutter,
            ..Inset::default()
        };
        let parts = self.spans(&week, spans, lanes, inset).layout(model, get);
        let view = View {
            wide: m.day * float(self.days.len()),
            high,
            set: self,
            week,
            parts,
        };
        let radius = inner_radius(t.radii.xl, m.inset);
        let still = |part: El| part.motion(Spring::NONE);
        let panel = still(bar::panel(col(), &t, m.inset)).min_h(0.0).shrink();
        // The shadow of the panel lies outside its clip.
        let inside = still(col())
            .w_full()
            .min_h(0.0)
            .shrink()
            .clip_corners([radius; 4]);
        let tray = still(col())
            .w_full()
            .min_h(0.0)
            .max_h_full()
            .shrink()
            .padding(m.inset)
            .radius(t.radii.xl)
            .fill(t.soft);
        let scrolls = still(col().w_full().min_h(0.0).shrink()).no_focus_ring();
        let scrolls = view.parts.view(scrolls, Axis::Both, view.content());
        let key = view_key(&view.set.key);
        let inside = inside
            .child(scrolls)
            .children(bars(&t, model.area(), &key, None, 0.0));
        let header = view.header(model);
        let tray = tray.child(header).child(panel.child(inside));
        let tray = view.parts.root(tray);
        let tray = if model.active().is_none() {
            let key = view.set.key.as_str();
            tray.focus_ring_for(key, FOCUS.width, FOCUS.offset, t.focus)
        } else {
            tray
        };
        disable_if(tray, view.set.disabled)
    }

    fn spans(&self, week: &Week, spans: Vec<Span>, lanes: u16, inset: Inset) -> Spans<S> {
        let m = self.theme.metrics.week;
        let today = self.now.and_then(|now| {
            let index = week.days().iter().position(|day| *day == now.day)?;
            u16::try_from(index).ok()
        });
        let from = self.working.map_or(MORNING, |(from, _)| from);
        let mut hours = week.hours(self.step, CLICK);
        hours.least = f64::from(m.event / m.hour * 60.0);
        hours.draws = true;
        hours.start = Some(f64::from(today.unwrap_or(0)) * 1440.0 + f64::from(from));
        let mut whole = week.whole_days();
        whole.draws = true;
        whole.options.lanes = lanes;
        let change = self.change.clone().map(|take| -> Handler<S> {
            let (week, events) = (week.clone(), self.events.clone());
            Rc::new(move |s, change, tx| {
                let before = find(&events, &change.span.id).map(|event| &event.slot);
                take(s, &week.change(change, before), tx)
            })
        });
        Spans {
            id: self.key.clone(),
            name: self.name.clone(),
            item: "event".into(),
            hint: self.hint.clone(),
            sheets: vec![whole, hours],
            spans,
            disabled: self.disabled,
            inset,
            label: self.labels(week),
            words: self.words.clone(),
            change,
            open: self.open.clone(),
        }
    }

    fn labels(&self, week: &Week) -> Label {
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
                Some(day.name.clone())
            };
            format!("{title}, {}", describe(&slot, day, |minute| time(minute)))
        })
    }
}

const LINE: f32 = 1.0;

fn find<'a>(events: &'a [Event], key: &str) -> Option<&'a Event> {
    events.iter().find(|event| event.key == key)
}

/// The most events that take the same whole day.
fn lanes(spans: &[Span]) -> u16 {
    let whole: Vec<_> = spans.iter().filter(|s| s.track == DAYS).cloned().collect();
    let lanes = stack_spans(&whole);
    let most = lanes.values().map(|lane| lane.lanes).max();
    u16::try_from(most.unwrap_or(0)).unwrap_or(u16::MAX)
}

fn float(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

fn restyle(part: El, style: Option<&Style>) -> El {
    match style {
        Some(style) => style(part),
        None => part,
    }
}

/// Text that a screen reader hears from the event or not at all.
fn words(value: impl Into<String>, font: theme::Text, color: Color) -> El {
    text(value.into())
        .font(text_style(font).features("'tnum' 1"))
        .color(color)
        .min_w(0.0)
        .shrink()
        .truncate()
        .a11y_hidden()
}

/// One view.
struct View<S> {
    set: WeekView<S>,
    week: Week,
    parts: Parts<S>,
    /// The least width of all days.
    wide: f32,
    /// The height of the row of whole days.
    high: f32,
}

impl<S: 'static> View<S> {
    fn header(&self, model: &Model) -> El {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let today = self.set.now.map(|now| now.day);
        let headings = self.week.days().iter().filter_map(|number| {
            let day = self.set.days.iter().find(|day| day.number == *number)?;
            let color = if today == Some(*number) {
                t.ink
            } else {
                t.muted
            };
            let cell = row()
                .key(format!("{}-day-{number}", self.set.key))
                .w_frac(1.0 / float(self.week.days().len()))
                .min_w(0.0)
                .h_full()
                .center_y()
                .px(m.padding)
                .motion(Spring::NONE);
            let cell = restyle(cell, self.set.heading_style.as_ref());
            Some(cell.child(words(day.label.as_str(), m.heading, color)))
        });
        let days = row()
            .absolute(0.0, 0.0)
            .w_full()
            .min_w(self.wide)
            .h_full()
            .motion(Spring::NONE)
            .children(headings.collect::<Vec<_>>());
        let clip = el().grow(1.0).min_w(0.0).h_full().clip_x();
        row()
            .w_full()
            .h(m.header)
            .motion(Spring::NONE)
            .child(el().w(m.gutter))
            .child(clip.child(model.area().beside(days)))
    }

    fn content(&self) -> El {
        let m = self.set.theme.metrics.week;
        col()
            .w_full()
            .min_w(m.gutter + self.wide)
            .motion(Spring::NONE)
            .child(self.whole_days())
            .child(self.hours())
    }

    /// The times or the label beside the days. They stay when the days scroll
    /// sideways.
    fn gutter(&self) -> El {
        col()
            .sticky_left(0.0)
            .w(self.set.theme.metrics.week.gutter)
            .h_full()
            .fill(self.set.theme.surface)
            .motion(Spring::NONE)
    }

    fn whole_days(&self) -> El {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let label = row()
            .w_full()
            .h(m.event + SPACE.tight * 2.0)
            .center_y()
            .justify_end()
            .px(m.padding)
            .child(words(self.set.all_day.as_str(), m.time, t.muted));
        let pieces = self.parts.pieces(WHOLE);
        let pieces = pieces.iter().map(|piece| self.event(WHOLE, piece, m.event));
        let surface = el().key(format!("{}-all-day", self.set.key)).pin(
            Some(0.0),
            Some(SPACE.tight),
            Some(0.0),
            Some(SPACE.tight),
        );
        let surface = self.parts.surface(surface, WHOLE);
        let days = el()
            .grow(1.0)
            .h_full()
            .motion(Spring::NONE)
            .children(self.seams())
            .child(surface.children(pieces.collect::<Vec<_>>()));
        // The gutter lies over the row, so it needs its own part of the line.
        let seam = || {
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(LINE)
                .fill(t.border)
        };
        row()
            .sticky_top(0.0)
            .w_full()
            .h(self.high)
            .fill(t.surface)
            .motion(Spring::NONE)
            .child(self.gutter().child(label).child(seam()))
            .child(days)
            .child(seam())
    }

    /// The lines between the days. The first parts them from the times.
    fn seams(&self) -> Vec<El> {
        let count = self.week.days().len();
        let seam = |at: usize| {
            el().absolute_frac(float(at) / float(count), 0.0)
                .w(LINE)
                .h_full()
                .fill(self.set.theme.border)
                .motion(Spring::NONE)
        };
        (0..count).map(seam).collect()
    }

    fn hours(&self) -> El {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let height = m.hour * 24.0;
        let pieces = self.parts.pieces(HOURS);
        let events = pieces.iter().map(|piece| {
            let [.., share] = piece.rect;
            self.event(HOURS, piece, share * height)
        });
        let lines = (1..24_u16).map(|hour| {
            el().pin(Some(0.0), Some(m.hour * f32::from(hour)), Some(0.0), None)
                .h(LINE)
                .fill(t.border)
        });
        let surface = el()
            .key(format!("{}-hours", self.set.key))
            .grow(1.0)
            .h_full()
            .children(self.shades())
            .children(lines.collect::<Vec<_>>())
            .children(self.seams());
        let surface = self
            .parts
            .surface(surface, HOURS)
            .children(events.collect::<Vec<_>>())
            .children(self.now());
        row()
            .w_full()
            .h(height)
            .motion(Spring::NONE)
            .child(self.times())
            .child(surface)
    }

    /// Shade the hours outside the working hours.
    fn shades(&self) -> Vec<El> {
        let Some((from, to)) = self.set.working else {
            return Vec::new();
        };
        let place = |minute: u16| f32::from(minute.min(1440)) / 1440.0;
        let shade = |from: f32, to: f32| {
            el().absolute_frac(0.0, from)
                .w_full()
                .h_frac((to - from).max(0.0))
                .fill(self.set.theme.soft)
                .motion(Spring::NONE)
        };
        vec![shade(0.0, place(from)), shade(place(to.max(from)), 1.0)]
    }

    fn times(&self) -> El {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let times = (1..24_u16).map(|hour| {
            let top = m.hour.mul_add(f32::from(hour), -m.time.line_height / 2.0);
            row()
                .pin(Some(0.0), Some(top), Some(0.0), None)
                .justify_end()
                .px(m.padding)
                .child(words((self.set.time)(hour * 60), m.time, t.muted))
        });
        self.gutter().children(times.collect::<Vec<_>>())
    }

    fn now(&self) -> Option<El> {
        let now = self.set.now?;
        let m = self.set.theme.metrics.week;
        let index = self.week.days().iter().position(|day| *day == now.day)?;
        let count = float(self.week.days().len());
        let color = self.set.theme.error;
        let dot = el()
            .absolute(-m.now / 2.0, (LINE - m.now) / 2.0)
            .size(m.now, m.now)
            .radius(m.now / 2.0)
            .fill(color);
        let line = el()
            .key(format!("{}-now", self.set.key))
            .absolute_frac(
                float(index) / count,
                f32::from(now.minute.min(1440)) / 1440.0,
            )
            .w_frac(1.0 / count)
            .h(LINE)
            .fill(color)
            .motion(Spring::NONE)
            .child(dot);
        Some(line)
    }

    fn event(&self, sheet: usize, piece: &Piece, height: f32) -> El {
        let t = &self.set.theme;
        let m = t.metrics.week;
        let event = find(&self.set.events, &piece.span.id);
        let (ink, fill, edge) = event.map_or(Tone::Neutral, |event| event.tone).colors(t);
        let held = self.parts.action(piece);
        // A piece that goes on elsewhere is open on that side.
        let (first, last) = (piece.starts, piece.ends);
        let round = |at: bool| if at { t.radii.sm } else { 0.0 };
        let line = |at: bool| if at { LINE } else { 0.0 };
        let (corners, edges) = if sheet == HOURS {
            (
                [round(first), round(first), round(last), round(last)],
                [line(first), LINE, line(last), LINE],
            )
        } else {
            (
                [round(first), round(last), round(last), round(first)],
                [LINE, line(last), LINE, line(first)],
            )
        };
        let face = el()
            .pin(Some(m.gap + LINE), Some(m.gap), Some(m.gap), Some(0.0))
            .corners(corners)
            .fill(t.surface)
            .motion(Spring::NONE);
        let face = if held.is_some() {
            face.box_shadow(Shadow {
                y: 2.0,
                blur: 6.0,
                color: t.popup_near,
                ..Shadow::default()
            })
        } else {
            face
        };
        let tint = col()
            .w_full()
            .h_full()
            .corners(corners)
            .fill(fill)
            .border_sides(edges, edge)
            .px(m.padding)
            .clip_corners(corners)
            .motion(Spring::NONE);
        let tint = restyle(tint, self.set.event_style.as_ref());
        let face = face.child(tint.child(self.text(piece, event, height, ink)));
        let face = if self.parts.is_active(piece) {
            let key = self.set.key.as_str();
            // The fill would cover a ring on the event itself.
            let over = el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .corners(corners)
                .motion(Spring::NONE)
                .a11y_hidden();
            face.child(over.focus_ring_for(key, FOCUS.width, -FOCUS.width, t.focus))
        } else {
            face
        };
        self.parts.span(el().child(face), sheet, piece)
    }

    /// The title and the time, on one line when the event is short.
    fn text(&self, piece: &Piece, event: Option<&Event>, height: f32, ink: Color) -> El {
        let m = self.set.theme.metrics.week;
        let title = event.map_or(&self.set.new_title, |event| &event.title);
        let title = words(title.as_str(), m.title, ink);
        let locked = event.is_some_and(|event| event.locked);
        let part = |part: &str| {
            let (key, id) = (&self.set.key, &piece.span.id);
            format!("{key}-{part}-{id}-{}", piece.index)
        };
        let lock = locked.then(|| {
            let lock = icon(&icons::LOCK, m.time.size).key(part("lock"));
            lock.color(ink).a11y_hidden()
        });
        let title = row()
            .key(part("title"))
            .min_w(0.0)
            .shrink()
            .center_y()
            .gap(SPACE.tight)
            .child(title)
            .children(lock);
        let slot = self.week.slot(&piece.span, event.map(|event| &event.slot));
        let line = row().w_full().h_full().min_w(0.0).center_y();
        if slot.all_day {
            // The title stays in view while the days scroll under it.
            return line.child(title.sticky_left(m.gutter + m.padding));
        }
        let time = (self.set.time)(slot.start.minute);
        let two = m.title.line_height + m.time.line_height + SPACE.tight * 2.0;
        if height - m.gap - LINE * 2.0 >= two {
            let time = format!("{time} – {}", (self.set.time)(slot.end.minute));
            col()
                .sticky_top(self.high)
                .w_full()
                .pt(SPACE.tight + LINE)
                .child(title)
                .child(words(time, m.time, ink))
        } else {
            line.gap(SPACE.inline)
                .child(title)
                .child(words(time, m.time, ink))
        }
    }
}
