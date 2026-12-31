// SPDX-License-Identifier: MIT-0

//! Rows, headings and the empty message of a list of options.

use super::list_row;
use super::scroll_area::bars;
use super::style::{Part, Theme, label, restyle};
use super::theme::SPACE;
use leno_rune::{
    listbox::{Item, Row, head_key, start},
    scroll_area::{Axis, ScrollArea},
};
use rune::{El, LiveRegion, col, el, row};

#[derive(Clone, Copy, Default)]
pub(crate) struct Options<'a> {
    pub groups: &'a [&'a str],
    pub empty: &'a str,
    /// Space above and below the empty text.
    pub gap: f32,
    pub style: Option<Part<'a>>,
}

impl Options<'_> {
    /// The scrolling view of the rows of the list `id`, to bind and pass to
    /// [`frame`]. `draw` returns an unbound row and `bind` attaches its handlers.
    pub fn view(
        &self,
        (id, theme): (&str, &Theme),
        area: &ScrollArea,
        rows: &[Row<'_, String>],
        draw: impl Fn(&Item<'_, String>) -> El,
        bind: impl Fn(El, &Item<'_, String>) -> El,
    ) -> El {
        let gap = theme.metrics.list.padding;
        let mut body = Body::new(col().w_full().child(start(id)));
        let mut run = None;
        for entry in rows {
            match entry {
                Row::Label(at) => {
                    let name = self.groups.get(*at).copied().unwrap_or_default();
                    let key = format!("{id}-group-{at}");
                    let group = col().key(key).w_full().role("group").label(name);
                    body.open(*at, group, heading(theme, name));
                }
                Row::Item(item) => {
                    body.leave(item.group);
                    if run != Some(item.group) {
                        run = Some(item.group);
                        body.lead.get_or_insert_default();
                    }
                    let line = bind(restyle(draw(item), self.style), item);
                    body.push(line, item.enabled.then(|| head_key(id, &item.key)));
                }
                Row::Separator => {
                    body.close();
                    let line = el().w_full().h(theme.metrics.separator).fill(theme.border);
                    body.push(col().w_full().py(gap).a11y_hidden().child(line), None);
                }
            }
        }
        let rows = body.done();
        let rows = if run.is_some() || self.empty.is_empty() {
            rows
        } else {
            rows.child(self.message(theme))
        };
        let view = col().w_full().min_h(0.0).shrink();
        area.viewport(view, &format!("{id}-list"), Axis::Vertical, rows)
            .focusable(false)
    }

    fn message(&self, theme: &Theme) -> El {
        let text = label(self.empty, theme.metrics.list.empty, theme.muted);
        row()
            .w_full()
            .min_h(theme.sizes().select_row)
            .py(self.gap)
            .center()
            .child(text.role("status").live_region(LiveRegion::Polite))
    }
}

/// Put a bound view into `panel` with its bar. It scrolls once it passes `height`.
pub(crate) fn frame(
    panel: El,
    (id, theme): (&str, &Theme),
    area: &ScrollArea,
    view: El,
    height: f32,
) -> El {
    let key = format!("{id}-list");
    let edge = theme.metrics.list.padding;
    let inner = col()
        .w_full()
        .min_h(0.0)
        .shrink()
        .child(view)
        .children(bars(theme, area, &key, None, edge));
    area.area(panel.max_h(height).padding(edge)).child(inner)
}

/// The list while it fills. `lead` holds the start of a group until the first
/// option that can take the highlight, so both scroll into view together.
struct Body {
    panel: El,
    group: Option<(usize, El)>,
    lead: Option<Vec<El>>,
}

impl Body {
    fn new(panel: El) -> Self {
        Self {
            panel,
            group: None,
            lead: None,
        }
    }

    fn open(&mut self, at: usize, group: El, heading: El) {
        self.close();
        self.group = Some((at, group));
        self.lead = Some(vec![heading]);
    }

    fn leave(&mut self, group: Option<usize>) {
        if self
            .group
            .as_ref()
            .is_some_and(|(at, _)| Some(*at) != group)
        {
            self.close();
        }
    }

    fn close(&mut self) {
        for held in self.lead.take().into_iter().flatten() {
            self.put(held);
        }
        if let Some((_, group)) = self.group.take() {
            self.panel.extend_children([group]);
        }
    }

    /// `head` is the key for the start of the group if this row completes it.
    fn push(&mut self, part: El, head: Option<String>) {
        match (self.lead.as_mut(), head) {
            (None, _) => self.put(part),
            (Some(start), None) => start.push(part),
            (Some(start), Some(key)) => {
                let head = col()
                    .key(key)
                    .w_full()
                    .children(start.drain(..))
                    .child(part);
                self.lead = None;
                self.put(head);
            }
        }
    }

    fn put(&mut self, part: El) {
        match &mut self.group {
            Some((_, group)) => group.extend_children([part]),
            None => self.panel.extend_children([part]),
        };
    }

    fn done(mut self) -> El {
        self.close();
        self.panel
    }
}

fn heading(theme: &Theme, name: &str) -> El {
    let text = label(name, theme.metrics.list.heading, theme.muted).truncate();
    row()
        .w_full()
        .h(theme.sizes().select_row)
        .center_y()
        .px(SPACE.stack)
        .a11y_hidden()
        .child(text)
}

/// An option as the select draws it, with a check mark while chosen.
pub(crate) fn option(theme: &Theme, item: &Item<'_, String>, lit: bool, chosen: bool) -> El {
    let line = list_row::option_row(theme, theme.sizes().select_row, SPACE.stack);
    let line = list_row::option(line, theme, item.label, item.enabled, lit);
    if chosen {
        list_row::check(line, theme)
    } else {
        line
    }
}
