// SPDX-License-Identifier: MIT-0

//! Rows, headings and the messages of a list of options.

use super::list_row;
use super::scroll_area::bars;
use super::spinner::Spinner;
use super::style::{Part, Theme, label, restyle};
use super::theme::{SPACE, TYPE};
use leno_rune::{
    async_options::{News, Notice, RETRY, announcement},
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
    pub words: Words<'a>,
}

/// What a list that loads its options says.
#[derive(Clone, Copy)]
pub(crate) struct Words<'a> {
    pub loading: &'a str,
    pub failed: &'a str,
    pub retry: &'a str,
    pub results: &'a dyn Fn(usize) -> String,
}

impl Default for Words<'_> {
    fn default() -> Self {
        Self {
            loading: "Loading",
            failed: "Could not load",
            retry: "Try again",
            results: &results,
        }
    }
}

fn results(count: usize) -> String {
    match count {
        0 => "No results".to_owned(),
        1 => "1 result".to_owned(),
        _ => format!("{count} results"),
    }
}

/// What a list shows in place of options or after them.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Below {
    Nothing,
    Empty,
    /// Keep the room of a message, because an answer is about to come.
    Pending,
    Loading,
}

impl Below {
    pub fn of(empty: bool, notice: Notice, loads: bool) -> Self {
        match notice {
            Notice::LoadingMore => Self::Loading,
            Notice::Loading if empty => Self::Loading,
            Notice::None if empty && loads => Self::Pending,
            Notice::None
            | Notice::Loading
            | Notice::Empty
            | Notice::Failed
            | Notice::FailedMore => {
                if empty {
                    Self::Empty
                } else {
                    Self::Nothing
                }
            }
        }
    }
}

/// The source of a list that loads its options, as the list shows it.
#[derive(Default)]
pub(crate) struct Loads {
    pub on: bool,
    pub notice: Notice,
    pub tail: Option<El>,
    /// The option that loads a failed list again is highlighted.
    pub retry_lit: bool,
}

impl Options<'_> {
    /// The scrolling view of the rows of the list `id`, to bind and pass to
    /// [`frame`]. `draw` returns an unbound row and `bind` attaches its handlers.
    pub fn view(
        &self,
        (id, theme): (&str, &Theme),
        area: &ScrollArea,
        rows: &[Row<'_, String>],
        loads: Loads,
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
                Row::Item(item) if item.key == RETRY => {
                    body.close();
                    run = Some(None);
                    let name = format!("{}. {}", self.words.failed, self.words.retry);
                    let item = Item {
                        label: &name,
                        ..item.clone()
                    };
                    let line = restyle(self.retry(theme, loads.retry_lit), self.style);
                    body.push(bind(line, &item), None);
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
        let rows = match Below::of(run.is_none(), loads.notice, loads.on) {
            Below::Empty if !self.empty.is_empty() => rows.child(self.message(theme, loads.on)),
            Below::Pending => rows.child(self.line(theme)),
            Below::Loading => rows.child(self.loading(theme, id)),
            Below::Nothing | Below::Empty => rows,
        };
        let rows = rows.children(loads.tail);
        let view = col().w_full().min_h(0.0).shrink();
        area.viewport(view, &format!("{id}-list"), Axis::Vertical, rows)
            .focusable(false)
    }

    /// A list that loads its options announces more than this message.
    fn message(&self, theme: &Theme, announced: bool) -> El {
        let text = label(self.empty, theme.metrics.list.empty, theme.muted);
        self.line(theme).child(if announced {
            text
        } else {
            text.role("status").live_region(LiveRegion::Polite)
        })
    }

    fn loading(&self, theme: &Theme, id: &str) -> El {
        let text = label(self.words.loading, theme.metrics.list.empty, theme.muted);
        self.line(theme)
            .key(format!("{id}-loading"))
            .gap(SPACE.inline)
            .child(Spinner::new(*theme).build(&format!("{id}-loading-spinner")))
            .child(text)
    }

    fn line(&self, theme: &Theme) -> El {
        row()
            .w_full()
            .min_h(theme.sizes().select_row)
            .py(self.gap)
            .center()
    }

    fn retry(&self, theme: &Theme, lit: bool) -> El {
        let line = list_row::option_row(theme, theme.sizes().select_row, SPACE.stack);
        let line = list_row::option(line, theme, self.words.failed, true, lit);
        line.child(label(self.words.retry, TYPE.body, theme.accent))
    }

    /// Announce what happened to a list that loads its options.
    pub fn voice(&self, id: &str, news: Option<(u64, News)>) -> Option<El> {
        let (number, news) = news?;
        let words = match news {
            News::Loading => self.words.loading.to_owned(),
            News::Results(count) => (self.words.results)(count),
            News::Empty if self.empty.is_empty() => (self.words.results)(0),
            News::Empty => self.empty.to_owned(),
            News::Failed => self.words.failed.to_owned(),
        };
        (!words.is_empty()).then(|| announcement(id, number, words))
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

/// Builder options for what a field says while its options load.
macro_rules! loading_options {
    () => {
        /// Shown and announced while options take a while to load.
        pub fn loading(mut self, text: &'a str) -> Self {
            self.options.words.loading = text;
            self
        }

        /// Shown once options could not load, and the words to load them again.
        pub fn failed(mut self, text: &'a str, retry: &'a str) -> Self {
            self.options.words.failed = text;
            self.options.words.retry = retry;
            self
        }

        /// Announces how many options a search found.
        pub fn results(mut self, text: &'a dyn Fn(usize) -> String) -> Self {
            self.options.words.results = text;
            self
        }
    };
}
pub(crate) use loading_options;
