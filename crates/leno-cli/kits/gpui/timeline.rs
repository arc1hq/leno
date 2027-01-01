// SPDX-License-Identifier: MIT-0

//! Dated events in order. The app formats the dates.

use gpui::{AnyElement, App, Div, SharedString, Stateful, Window, div, prelude::*, px};
use leno_gpui::timeline::{self, Events, Line, Place};

use super::style::{Theme, halo, typography};

/// One event. Its key identifies it in the view.
#[must_use]
pub struct Event {
    key: SharedString,
    title: SharedString,
    time: Option<SharedString>,
    heading: Option<SharedString>,
    icon: Option<AnyElement>,
    content: Option<AnyElement>,
}

impl Event {
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            time: None,
            heading: None,
            icon: None,
            content: None,
        }
    }

    /// When it happened, in words.
    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// Group events under a heading, such as a day. Events in a row with the same
    /// heading share it, and one without a heading stays with those before it.
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Mark the event with a decorative icon instead of a dot.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Show anything below the title. A screen reader reads plain text. Write
    /// text inside another element with `gpui::text!`, so that it is read too.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(timeline::content("content", content));
        self
    }
}

/// Events joined by a line, in one Tab stop. The arrow keys move between them.
#[must_use]
pub struct Timeline {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    events: Vec<Event>,
    pending: bool,
    rtl: bool,
}

impl Timeline {
    pub fn new(
        theme: Theme,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        events: impl IntoIterator<Item = Event>,
    ) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            events: events.into_iter().collect(),
            pending: false,
            rtl: false,
        }
    }

    /// The last event has not happened yet.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Put the line at the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn build(mut self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let m = self.theme.metrics.timeline;
        let events = std::mem::take(&mut self.events);
        let keys = events.iter().map(|event| event.key.clone());
        let bound = timeline::bind(self.key.clone(), keys, window, cx);
        let headings = events.iter().map(|event| event.heading.clone());
        let places = timeline::places(headings, self.pending);
        // Every marker has the same middle.
        let rail = if events.iter().any(|event| event.icon.is_some()) {
            m.disc
        } else {
            m.dot
        };
        let count = events.len();
        let key = self.key.clone();
        let mut root = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .flex()
            .flex_col()
            .w_full();
        for (at, (event, place)) in events.into_iter().zip(places).enumerate() {
            if let Some(heading) = event.heading.clone().filter(|_| place.heading) {
                root = root.child(self.heading(at, heading));
            }
            let last = at + 1 == count;
            let row = self.event(event, place, last, rail, bound.is_focus_visible(at, window));
            root = root.child(row(&bound, at));
        }
        bound.list(root, self.name)
    }

    fn heading(&self, at: usize, name: SharedString) -> Stateful<Div> {
        let m = self.theme.metrics.timeline;
        let line = typography(div(), m.heading)
            .id(("heading", at))
            .pb(px(m.gap))
            .text_color(self.theme.muted)
            .when(self.rtl, Styled::text_right)
            .child(name.clone());
        timeline::heading(line, name)
    }

    fn event(
        &self,
        event: Event,
        place: Place,
        last: bool,
        rail: f32,
        ringed: bool,
    ) -> impl FnOnce(&Events, usize) -> Stateful<Div> + use<> {
        let t = &self.theme;
        let m = t.metrics.timeline;
        let pending = last && self.pending;
        let time = event.time.clone().map(|time| {
            typography(div(), m.time)
                .flex_none()
                .text_color(t.muted)
                .child(time)
        });
        let title = typography(div(), m.title)
            .min_w_0()
            .text_color(if pending { t.muted } else { t.ink })
            .child(event.title.clone());
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(m.gap))
            .when(self.rtl, Styled::flex_row_reverse)
            .child(title)
            .children(time);
        let content = event.content.map(|content| {
            typography(div(), m.content)
                .pt(px(m.rest))
                .text_color(t.muted)
                .child(content)
        });
        let body = div()
            .relative()
            .flex_1()
            .min_w_0()
            .when(self.rtl, Styled::text_right)
            .when(!last, |el| el.mb(px(m.space)))
            .child(head)
            .children(content)
            .when(ringed, |el| el.child(halo(t, t.radii.sm)));
        let key = event.key.clone();
        let row = div()
            .id(event.key)
            .debug_selector(move || key.to_string())
            .flex()
            .w_full()
            .gap(px(m.gap))
            .when(self.rtl, Styled::flex_row_reverse)
            .child(self.rail(event.icon, place.line, pending, rail))
            .child(body);
        let (title, time) = (event.title, event.time);
        move |bound, at| bound.event(at, row, title, time)
    }

    /// The marker beside the title, and the line down to the next one.
    fn rail(&self, icon: Option<AnyElement>, line: Line, pending: bool, width: f32) -> Div {
        let t = &self.theme;
        let m = t.metrics.timeline;
        let marker = match icon {
            Some(icon) => div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(m.disc))
                .bg(t.chip)
                .text_color(t.muted)
                .child(div().size(px(m.icon)).child(icon)),
            None if pending => div().size(px(m.dot)).border_1().border_color(t.choice_edge),
            None => div().size(px(m.dot)).bg(t.choice_edge),
        };
        // The title sets the height, so a taller disc reaches above and below it.
        let top = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(m.title.line_height))
            .child(marker.flex_none().rounded_full());
        let reach = (width - m.title.line_height) / 2. + m.rest;
        let line = match line {
            Line::None => None,
            Line::Solid => Some(div().w(px(m.line)).bg(t.border)),
            Line::Pending => Some(
                div()
                    .w_0()
                    .border_l(px(m.line))
                    .border_dashed()
                    .border_color(t.choice_edge),
            ),
        };
        div()
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .w(px(width))
            .child(top)
            .children(line.map(|line| line.flex_1().my(px(reach))))
    }
}
