// SPDX-License-Identifier: MIT-0

//! Dated events in order. The app formats the dates.

use super::style::{Theme, label};
use super::theme::FOCUS;
use leno_rune::timeline::{self, Line, Place};
use rune::{El, col, el, row};

/// One event. Its key must be unique in the view.
#[must_use]
pub struct Event<'a> {
    key: &'a str,
    title: &'a str,
    time: Option<&'a str>,
    heading: Option<&'a str>,
    icon: Option<El>,
    content: Option<El>,
}

impl<'a> Event<'a> {
    pub const fn new(key: &'a str, title: &'a str) -> Self {
        Self {
            key,
            title,
            time: None,
            heading: None,
            icon: None,
            content: None,
        }
    }

    /// When it happened, in words.
    pub fn time(mut self, time: &'a str) -> Self {
        self.time = Some(time);
        self
    }

    /// Group events under a heading, such as a day. Events in a row with the same
    /// heading share it, and one without a heading stays with those before it.
    pub fn heading(mut self, heading: &'a str) -> Self {
        self.heading = Some(heading);
        self
    }

    /// Mark the event with a decorative icon instead of a dot.
    pub fn icon(mut self, icon: El) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Show anything below the title. Text needs `.wrap()` to use more lines.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }
}

/// Events joined by a line, in one Tab stop. The arrow keys move between them.
#[must_use]
pub struct Timeline<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    events: Vec<Event<'a>>,
    pending: bool,
}

impl<'a> Timeline<'a> {
    pub fn new(
        theme: Theme,
        key: &'a str,
        name: &'a str,
        events: impl IntoIterator<Item = Event<'a>>,
    ) -> Self {
        Self {
            theme,
            key,
            name,
            events: events.into_iter().collect(),
            pending: false,
        }
    }

    /// The last event has not happened yet.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    pub fn build(mut self) -> El {
        let m = self.theme.metrics.timeline;
        let events = std::mem::take(&mut self.events);
        let headings = events.iter().map(|event| event.heading);
        let places = timeline::places(headings, self.pending);
        // Every marker has the same middle.
        let rail = if events.iter().any(|event| event.icon.is_some()) {
            m.disc
        } else {
            m.dot
        };
        let count = events.len();
        let mut root = col().key(self.key).label(self.name).w_full();
        for (at, (event, place)) in events.into_iter().zip(places).enumerate() {
            if let Some(heading) = event.heading.filter(|_| place.heading) {
                let line = label(heading, m.heading, self.theme.muted)
                    .key(format!("{}-heading", event.key))
                    .mb(m.gap);
                root = root.child(timeline::heading(line, heading));
            }
            let (title, time) = (event.title, event.time);
            let row = self.event(event, place, at + 1 == count, rail);
            root = root.child(timeline::event(row, at, count, title, time));
        }
        timeline::list(root)
    }

    fn event(&self, event: Event<'_>, place: Place, last: bool, rail: f32) -> El {
        let t = &self.theme;
        let m = t.metrics.timeline;
        let pending = last && self.pending;
        let ink = if pending { t.muted } else { t.ink };
        let title = label(event.title, m.title, ink).min_w(0.0).shrink().wrap();
        let mut head = row()
            .flex_wrap()
            .center_y()
            .justify_between()
            .gaps(0.0, m.gap)
            .child(title.a11y_hidden());
        if let Some(time) = event.time {
            head = head.child(label(time, m.time, t.muted).a11y_hidden());
        }
        let mut body = col()
            .key(format!("{}-body", event.key))
            .grow(1.0)
            .min_w(0.0)
            .shrink()
            .radius(t.radii.sm)
            .focus_ring_for(event.key, FOCUS.width, FOCUS.offset, t.focus)
            .child(head);
        if let Some(content) = event.content {
            body = body.child(col().pt(m.rest).child(content));
        }
        if !last {
            body = body.mb(m.space);
        }
        row()
            .key(event.key)
            .w_full()
            .gap(m.gap)
            .no_focus_ring()
            .child(self.rail(event.icon, place.line, pending, rail))
            .child(body)
    }

    /// The marker beside the title, and the line down to the next one.
    fn rail(&self, icon: Option<El>, line: Line, pending: bool, width: f32) -> El {
        let t = &self.theme;
        let m = t.metrics.timeline;
        let dot = el().size(m.dot, m.dot).radius(m.dot / 2.0);
        let marker = match icon {
            Some(icon) => row()
                .center()
                .size(m.disc, m.disc)
                .radius(m.disc / 2.0)
                .fill(t.chip)
                .child(icon),
            None if pending => dot.border(1.0, t.choice_edge),
            None => dot.fill(t.choice_edge),
        };
        // The title sets the height, so a taller disc reaches above and below it.
        let top = row().center().h(m.title.line_height).child(marker);
        let reach = (width - m.title.line_height) / 2.0 + m.rest;
        let rail = col().w(width).items_center().child(top).a11y_hidden();
        let line = match line {
            Line::None => return rail,
            Line::Solid => el().w(m.line).fill(t.border),
            Line::Pending => self.dashes(),
        };
        rail.child(line.grow(1.0).my(reach))
    }

    /// Dashes run around a whole border, so show only its left side.
    fn dashes(&self) -> El {
        let m = self.theme.metrics.timeline;
        let border = el()
            .pin(Some(0.0), Some(0.0), None, Some(0.0))
            .w(m.line * 4.0)
            .border(m.line, self.theme.choice_edge)
            .border_dash(m.line * 3.0, m.line * 3.0);
        el().w(m.line).clip_x().child(border)
    }
}
